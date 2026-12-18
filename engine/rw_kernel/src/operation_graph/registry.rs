//! R3 module extracted from operation_graph.rs. Public data/serialisation contracts unchanged.
use super::*;
struct Slot {runtime:Arc<dyn OperationProvider>,manifest:OperationProviderDescriptor,enabled:bool}
#[derive(Default)]
pub struct OperationRegistry {slots:BTreeMap<String,Slot>,owners:BTreeMap<String,String>,revision:u64}
impl OperationRegistry {
    pub fn with_builtins()->Self {let mut r=Self::default();r.register(Arc::new(GeometryOperations)).expect("builtin operation provider");r.register(Arc::new(PrimitiveOperations)).expect("parametric primitive provider");r.register(Arc::new(ProfileOperations)).expect("profile operations");r.register(Arc::new(BodyOperations)).expect("body operations");r.register(Arc::new(OutputOperations)).expect("output operations");r.register(Arc::new(ParameterOperations)).expect("parameter operations");r}
    pub fn register(&mut self,runtime:Arc<dyn OperationProvider>)->Result<(),String>{
        let mut manifest=runtime.descriptor();
        for operation in &mut manifest.operations {
            for p in &operation.parameters {
                if p.kind=="number" && !operation.inputs.iter().chain(operation.optional_inputs.iter()).any(|port|port.id==p.id) {
                    operation.optional_inputs.push(PortDescriptor{id:p.id.clone(),type_id:PARAM_VALUE_TYPE.into()});
                }
            }
        }
        if manifest.provider_id.is_empty()||self.slots.contains_key(&manifest.provider_id)||manifest.operations.is_empty(){return Err("INVALID_OPERATION_PROVIDER".into())}
        let mut unique=BTreeSet::new();
        for op in &manifest.operations{
            if op.operation_id.is_empty()||op.provider_id!=manifest.provider_id||!unique.insert(op.operation_id.clone())||self.owners.contains_key(&op.operation_id){return Err("DUPLICATE_OPERATION_ID".into())}
            for field in &op.parameters {
                if field.kind=="number" && !matches!(field.value_type.as_deref(),Some("integer"|"length"|"angle"|"scalar")) {
                    return Err("INVALID_NUMERIC_PARAMETER_VALUE_TYPE".into());
                }
            }
            for ports in [&op.inputs,&op.optional_inputs,&op.outputs] {let mut names=BTreeSet::new();for p in ports {if p.id.is_empty()||p.type_id.is_empty()||!names.insert(&p.id){return Err("INVALID_OPERATION_PORT".into())}}}
            let mut input_names=BTreeSet::new();for port in op.inputs.iter().chain(op.optional_inputs.iter()){if !input_names.insert(&port.id){return Err("DUPLICATE_INPUT_PORT".into())}}
            let mut groups=BTreeSet::new();for g in &op.dynamic_inputs{if g.group_key.is_empty()||!groups.insert(&g.group_key)||g.accepted_types.is_empty()||g.min_count>g.max_count||g.max_count>63{return Err("INVALID_DYNAMIC_PORT_GROUP".into())}}
        }
        for op in &manifest.operations{self.owners.insert(op.operation_id.clone(),manifest.provider_id.clone());}
        self.slots.insert(manifest.provider_id.clone(),Slot{runtime,manifest,enabled:true});self.revision+=1;Ok(())
    }
    pub fn set_enabled(&mut self,id:&str,enabled:bool)->Result<(),String>{
        let slot=self.slots.get_mut(id).ok_or("OPERATION_PROVIDER_MISSING")?;
        if slot.enabled!=enabled{slot.enabled=enabled;self.revision+=1;}Ok(())
    }
    pub fn operation(&self,id:&str)->Result<&OperationDescriptor,String>{
        let owner=self.owners.get(id).ok_or("OPERATION_MISSING")?;
        let slot=self.slots.get(owner).ok_or("OPERATION_PROVIDER_MISSING")?;
        if !slot.enabled{return Err("OPERATION_PROVIDER_DISABLED".into())}
        slot.manifest.operations.iter().find(|op|op.operation_id==id).ok_or_else(||"OPERATION_MISSING".into())
    }
    pub fn snapshot(&self)->OperationRegistrySnapshot{
        let mut operations=vec![];let mut providers=vec![];
        for (id,slot) in &self.slots{providers.push(OperationProviderStatus{provider_id:id.clone(),enabled:slot.enabled});
            for o in &slot.manifest.operations{let mut op=o.clone();op.available=slot.enabled;operations.push(op);}}
        OperationRegistrySnapshot{revision:self.revision,operations,providers}
    }
    pub fn evaluate(&self,graph:&OperationGraph,context:&Value)->Result<TypedValue,String>{
        if graph.node(&graph.output_node).is_none(){return Err("GRAPH_OUTPUT_MISSING".into())}
        graph.check_cycles()?;
        let mut visited=BTreeMap::<String,PortValues>::new();
        fn visit(id:&str,g:&OperationGraph,r:&OperationRegistry,ctx:&Value,done:&mut BTreeMap<String,PortValues>)->Result<(),String>{
            if done.contains_key(id){return Ok(())}
            let node=g.node(id).ok_or("GRAPH_NODE_MISSING")?;
            let descriptor=r.operation(&node.operation_id)?;
            let owner=r.owners.get(&node.operation_id).ok_or("OPERATION_MISSING")?;
            let slot=r.slots.get(owner).ok_or("OPERATION_PROVIDER_MISSING")?;
            let mut inputs=PortValues::new();
            for port in &descriptor.inputs {
                let link=g.connections.iter().find(|e|e.to_node==id&&e.to_port==port.id).ok_or_else(||format!("GRAPH_INPUT_UNCONNECTED:{id}:{}",port.id))?;
                visit(&link.from_node,g,r,ctx,done)?;
                let value=done.get(&link.from_node).and_then(|p|p.get(&link.from_port)).ok_or("GRAPH_UPSTREAM_PORT_MISSING")?.clone();
                if value.type_id!=port.type_id{return Err("GRAPH_PORT_TYPE_MISMATCH".into())}
                inputs.insert(port.id.clone(),value);
            }
            for port in &descriptor.optional_inputs {
                if let Some(link)=g.connections.iter().find(|e|e.to_node==id&&e.to_port==port.id){
                    visit(&link.from_node,g,r,ctx,done)?;
                    let value=done.get(&link.from_node).and_then(|p|p.get(&link.from_port)).ok_or("GRAPH_UPSTREAM_PORT_MISSING")?.clone();
                    if value.type_id!=port.type_id{return Err("GRAPH_PORT_TYPE_MISMATCH".into())}
                    inputs.insert(port.id.clone(),value);
                }
            }
            for instance in g.dynamic_ports.iter().filter(|p|p.node_id==id){
                let group=descriptor.dynamic_inputs.iter().find(|group|group.group_key==instance.group_key).ok_or("GRAPH_DYNAMIC_GROUP_MISSING")?;
                if let Some(link)=g.connections.iter().find(|e|e.to_node==id&&e.to_port==instance.port_uid){
                    visit(&link.from_node,g,r,ctx,done)?;
                    let value=done.get(&link.from_node).and_then(|p|p.get(&link.from_port)).ok_or("GRAPH_UPSTREAM_PORT_MISSING")?.clone();
                    if !group.accepted_types.contains(&value.type_id){return Err("GRAPH_PORT_TYPE_MISMATCH".into())}
                    inputs.insert(instance.port_uid.clone(),value);
                }
            }
            let mut resolved_parameters=node.parameters.clone();
            for p in &descriptor.parameters {
                if p.kind!="number" {continue;}
                if let Some(input)=inputs.get(&p.id) {
                    let source=input.data.get("value").and_then(Value::as_f64).ok_or("GRAPH_PARAMETER_VALUE_INVALID")?;
                    let actual_type=input.data.get("valueType").and_then(Value::as_str).ok_or("GRAPH_PARAMETER_TYPE_REQUIRED")?;
                    let expected=p.value_type.as_deref().ok_or("GRAPH_PARAMETER_DESCRIPTOR_TYPE_MISSING")?;
                    if actual_type!=expected{return Err(format!("GRAPH_PARAMETER_TYPE_MISMATCH:{}",p.id))}
                    if expected=="integer"&&source.fract()!=0. {return Err("GRAPH_PARAMETER_INTEGER_REQUIRED".into())}
                    let limit=p.min.is_some_and(|v|source<v)||p.max.is_some_and(|v|source>v);
                    if !source.is_finite()||limit {return Err(format!("GRAPH_PARAMETER_TARGET_RANGE:{}",p.id))}
                    resolved_parameters.as_object_mut().ok_or("GRAPH_NODE_PARAMETERS_INVALID")?.insert(p.id.clone(),json!(source));
                }
            }
            let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||slot.runtime.execute(&node.operation_id,&resolved_parameters,&inputs,ctx))).map_err(|_|format!("OPERATION_PANIC:{id}"))??;
            for (name,value) in &result{
                let declared=descriptor.outputs.iter().find(|p|&p.id==name).ok_or("GRAPH_UNDECLARED_OUTPUT")?;
                if value.type_id!=declared.type_id{return Err("GRAPH_OUTPUT_TYPE_MISMATCH".into())}
            }
            done.insert(id.into(),result);Ok(())
        }
        visit(&graph.output_node,graph,self,context,&mut visited)?;
        let out=visited.get(&graph.output_node).ok_or("GRAPH_OUTPUT_MISSING")?;
        out.values().next().cloned().ok_or_else(||"GRAPH_OUTPUT_EMPTY".into())
    }
}


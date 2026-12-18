//! R3 graph mutations: nodes, wires, dynamic ports and cycle checks.
use super::*;
impl OperationGraph {
    pub fn node(&self,id:&str)->Option<&OperationNode>{self.nodes.iter().find(|n|n.id==id)}
    pub fn insert(&mut self,node:OperationNode)->Result<(),String>{
        if node.id.trim().is_empty()||self.node(&node.id).is_some(){return Err("DUPLICATE_OR_EMPTY_GRAPH_NODE".into())}
        if self.nodes.len()>=512{return Err("GRAPH_NODE_LIMIT".into())}
        self.nodes.push(node);Ok(())
    }
    pub fn remove(&mut self,id:&str)->Result<(),String>{
        if id==self.output_node{return Err("CANNOT_REMOVE_OUTPUT_NODE".into())}
        let before=self.nodes.len();self.nodes.retain(|n|n.id!=id);
        if self.nodes.len()==before{return Err("GRAPH_NODE_NOT_FOUND".into())}
        self.connections.retain(|c|c.from_node!=id&&c.to_node!=id);self.dynamic_ports.retain(|p|p.node_id!=id);Ok(())
    }
    /// Resolve port types through the module manifest, never operation-id specific branches.
    pub fn connect(&mut self,registry:&OperationRegistry,c:Connection)->Result<(),String>{
        let from=self.node(&c.from_node).ok_or("GRAPH_SOURCE_MISSING")?;
        let to=self.node(&c.to_node).ok_or("GRAPH_TARGET_MISSING")?;
        // An exposed owned parameter is a reference to its owner's field,
        // not an independent source for overriding that same field.
        if from.operation_id==PARAMETER_NODE {
          let uid=from.parameters.get("parameterUid").and_then(Value::as_str);
          if uid.is_some_and(|uid|self.interface_parameters.iter().any(|p|p.uid==uid&&p.owner.as_ref().is_some_and(|o|o.node_id==c.to_node&&o.parameter_id==c.to_port))){
             return Err("GRAPH_OWNED_REFERENCE_SELF_INPUT".into())
          }
        }
        let output=registry.operation(&from.operation_id)?.outputs.iter().find(|p|p.id==c.from_port).ok_or("GRAPH_OUTPUT_PORT_MISSING")?;
        let descriptor=registry.operation(&to.operation_id)?;
        let accepts=if let Some(p)=descriptor.inputs.iter().chain(descriptor.optional_inputs.iter()).find(|p|p.id==c.to_port){vec![p.type_id.clone()]}
          else if let Some(instance)=self.dynamic_ports.iter().find(|p|p.node_id==c.to_node && p.port_uid==c.to_port){
            descriptor.dynamic_inputs.iter().find(|g|g.group_key==instance.group_key).ok_or("GRAPH_DYNAMIC_GROUP_MISSING")?.accepted_types.clone()
          }else{return Err("GRAPH_INPUT_PORT_MISSING".into())};
        if !accepts.contains(&output.type_id){return Err("GRAPH_PORT_TYPE_MISMATCH".into())}
        // Exactly one active source per node field: Graph Interface legacy binding
        // and a typed edge may not drive the same endpoint simultaneously.
        if self.interface_parameters.iter().any(|p|p.bindings.iter().any(|b|b.node_id==c.to_node && b.parameter_id==c.to_port)) {
            return Err("GRAPH_PARAMETER_INPUT_CONFLICT".into())
        }
        let previous=self.connections.clone();
        self.connections.retain(|e|e.to_node!=c.to_node||e.to_port!=c.to_port);
        self.connections.push(c);
        if self.check_cycles().is_err(){self.connections=previous;return Err("GRAPH_CYCLE".into())}
        Ok(())
    }
    pub fn add_port(&mut self,registry:&OperationRegistry,node_id:&str,group_key:&str)->Result<String,String>{
        let node=self.node(node_id).ok_or("GRAPH_NODE_NOT_FOUND")?;
        let group=registry.operation(&node.operation_id)?.dynamic_inputs.iter().find(|g|g.group_key==group_key).ok_or("GRAPH_DYNAMIC_GROUP_MISSING")?;
        let count=self.dynamic_ports.iter().filter(|p|p.node_id==node_id&&p.group_key==group_key).count();
        if count>=group.max_count as usize{return Err("GRAPH_DYNAMIC_PORT_LIMIT".into())}
        let mut serial=self.next_dynamic_port_id.max(2);
        loop {
            if serial>1_000_000{return Err("GRAPH_PORT_ID_EXHAUSTED".into())}
            let candidate=format!("port_{serial:04}");
            // Counter is persisted/untrusted; port UID is the identity, never the counter.
            if !self.dynamic_ports.iter().any(|p|p.node_id==node_id&&p.port_uid==candidate){break}
            serial=serial.checked_add(1).ok_or("GRAPH_PORT_ID_EXHAUSTED")?;
        }
        let uid=format!("port_{serial:04}");
        self.next_dynamic_port_id=serial.checked_add(1).ok_or("GRAPH_PORT_ID_EXHAUSTED")?;
        self.dynamic_ports.push(crate::node_contract::PortInstance{node_id:node_id.into(),group_key:group_key.into(),port_uid:uid.clone(),label:format!("Body {}",count+1)});
        Ok(uid)
    }
    pub fn remove_port(&mut self,registry:&OperationRegistry,node_id:&str,port_uid:&str)->Result<(),String>{
        let port=self.dynamic_ports.iter().find(|p|p.node_id==node_id&&p.port_uid==port_uid).ok_or("GRAPH_DYNAMIC_PORT_MISSING")?.clone();
        let node=self.node(node_id).ok_or("GRAPH_NODE_NOT_FOUND")?;
        let group=registry.operation(&node.operation_id)?.dynamic_inputs.iter().find(|g|g.group_key==port.group_key).ok_or("GRAPH_DYNAMIC_GROUP_MISSING")?;
        let count=self.dynamic_ports.iter().filter(|p|p.node_id==node_id&&p.group_key==port.group_key).count();
        if count<=group.min_count as usize{return Err("GRAPH_DYNAMIC_PORT_REQUIRED".into())}
        self.dynamic_ports.retain(|p|p.node_id!=node_id||p.port_uid!=port_uid);
        self.connections.retain(|e|e.to_node!=node_id||e.to_port!=port_uid);Ok(())
    }
    pub fn disconnect(&mut self,to_node:&str,to_port:&str)->Result<(),String>{
        let old=self.connections.len();self.connections.retain(|c|c.to_node!=to_node||c.to_port!=to_port);
        if old==self.connections.len(){return Err("GRAPH_CONNECTION_NOT_FOUND".into())}Ok(())
    }
    pub fn check_cycles(&self)->Result<(),String>{
        let mut complete=BTreeSet::new();let mut active=BTreeSet::new();
        fn visit(id:&str,graph:&OperationGraph,complete:&mut BTreeSet<String>,active:&mut BTreeSet<String>)->Result<(),String>{
            if complete.contains(id){return Ok(())}
            if !active.insert(id.to_owned()){return Err("GRAPH_CYCLE".into())}
            for c in graph.connections.iter().filter(|c|c.to_node==id){
                if graph.node(&c.from_node).is_none(){return Err("GRAPH_SOURCE_MISSING".into())}
                visit(&c.from_node,graph,complete,active)?;
            }
            active.remove(id);complete.insert(id.into());Ok(())
        }
        for node in &self.nodes{visit(&node.id,self,&mut complete,&mut active)?;}
        Ok(())
    }
}


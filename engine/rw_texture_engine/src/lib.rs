//! Pure baked texture2d reference library. No Host, renderer, or resource IO.
mod contract;
mod authoring;
pub mod pcs;
pub use authoring::{AUTHORING_SCHEMA,Conversion,authoring_registry,policy_projection,connection_valid,conversion_signature,convert_uniform_point,parameter_metadata,validate_authoring_parameter,authoring_family,local_uniform,local_value_valid,default_uv,default_boundary,retired_authoring_operator,local_default};
mod registry;
mod plan;
mod constant_output;
pub use constant_output::ConstantOutput;
mod evaluate;
mod ops;
pub use ops::evaluate_normal_combine_point;
mod surface_shape;
mod surface_shape_ops;
mod surface_array;
mod surface_mask;
pub use surface_mask::{evaluate_mask_point, mask_point_arity};
mod surface_distance;
mod surface_profile;
mod height_metadata;
mod composite;
mod system_library;
mod system_library_index;
pub use system_library::{system_record,system_module_rows,system_closure,system_preset_meta};
pub use composite::{prepare_with_recipes, prepare_with_recipes_and_images, composite_image_key, composite_bundle_metadata, CompositeInterface, ResolvedRecipeRevision, COMPOSITE_CALL};
pub use height_metadata::{HeightRange,recipe_height_range,png_height_range,HEIGHT_RANGE_KEYWORD};

pub use contract::{parse_recipe, parse_instance, Recipe, Instance, ResourceRef, Diagnostic, Result, RECIPE_SCHEMA};
pub use registry::{describe_registry, Operator, Port, PortType};
pub use plan::{prepare, Plan, DistanceQuality, output_field_type};
pub use evaluate::{generate, generate_cached, FieldCache, Draft, Output};

mod identity;
mod field_admission;
pub use field_admission::{evaluate_admitted_fields, evaluate_admitted_fields_cached, evaluate_admitted_fields_for_outputs, evaluate_admitted_fields_cached_for_outputs, AdmittedFields, FieldLease, ClippingPolicy, ChannelRange};
mod encode;
pub use identity::SemanticIdentity;
pub use encode::{generate_encoded,generate_encoded_cached, EncodedDraft, EncodedOutput};

mod generator_interface;
pub use generator_interface::{inspect_generator_interface,check_generator_update,prepare_generator_update,GeneratorInterface,GeneratorParameter,GeneratorOutput,evaluate_admitted_source};
mod staging;
pub use staging::validate_payload as validate_generated_payload;
mod builtin;
pub use builtin::{source as builtin_recipe_source,authoring_source as authoring_builtin_recipe_source,authoring_interface as authoring_builtin_generator_interface,builtin_public_descriptor,prepare_builtin_pcs_candidate,prepare_builtin_preview,prepare_builtin_preview_set,builtin_catalog,builtin_catalog_report,preview_builtin,bake_builtin_draft,parse_builtin_preview,BuiltinPreviewRequest,StagedBuiltinSet,stage_builtin_set,validate_builtin_payload,prepare_builtin_production,prepare_builtin_material_outputs,stage_builtin_production};

mod image_sample;
pub use image_sample::ResolvedImage;
pub use plan::prepare_with_images;
mod image_import;
pub use image_import::{encode_import_samples,decode_tga};
mod image_edit;
pub use image_edit::{edit_png,edit_png_stack,preview_png_stack,histogram_png_stack,ImageOperation,ResampleMethod,MAX_IMAGE_OPERATIONS};

pub use image_edit::{derive_image_png,image_mip0_difference,DerivedImageOperation,DerivedLane};

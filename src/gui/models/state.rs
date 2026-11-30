use bevy::math::{Vec2, Vec3, Vec4};
use bevy::reflect::{PartialReflect, ReflectRef};
// ====================
// Particles.
// ====================
use bevy_hanabi::graph::expr::TernaryOperator;
use bevy_hanabi::graph::{
    BinaryOperator,
    BuiltInOperator,
    Expr,
    ExprHandle,
    Module,
    ScalarValue,
    UnaryOperator,
    Value,
};
use bevy_hanabi::{
    AccelModifier,
    AlphaMode,
    Attribute,
    BoxedModifier,
    ColorOverLifetimeModifier,
    ConformToSphereModifier,
    CpuValue,
    EffectAsset,
    Gradient,
    ImageSampleMapping,
    LinearDragModifier,
    Modifier,
    ModifierContext,
    MotionIntegration,
    OrientMode,
    OrientModifier,
    ParticleTextureModifier,
    Property,
    RadialAccelModifier,
    RenderModifier,
    RoundModifier,
    ScalarType,
    SetAttributeModifier,
    SetPositionCircleModifier,
    SetPositionCone3dModifier,
    SetPositionSphereModifier,
    SetVelocityCircleModifier,
    SetVelocitySphereModifier,
    SetVelocityTangentModifier,
    ShapeDimension,
    SizeOverLifetimeModifier,
    SlotDimension,
    SpawnerSettings,
    TangentAccelModifier,
    ValueType,
    VectorType,
};

// ====================
// Editor.
// ====================
use crate::gui::expr::{XBinaryOp, XBuiltInOp, XExpr, XUnaryOp, XValue};
use crate::gui::inspectors::spawner::SpawnerData;
use crate::gui::models::attr::XAttr;
use crate::gui::models::color::HdrColor;
use crate::gui::models::key_value::{KeyValue, KeyValueEntry};
use crate::gui::models::modifier::{
    XAccelModifier,
    XForceFieldSource,
    XInitModifier,
    XLinearDragModifier,
    XOrientMode,
    XOrientModifier,
    XParticleTexture,
    XParticleTextureModifier,
    XRadialAccelModifier,
    XRenderModifier,
    XRoundModifier,
    XSetAttributeModifier,
    XSetPositionCircleModifier,
    XSetPositionCone3dModifier,
    XSetPositionSphereModifier,
    XSetVelocityCircleModifier,
    XSetVelocitySphereModifier,
    XSetVelocityTangentModifier,
    XTangentAccelModifier,
    XUpdateModifier,
};
use crate::gui::models::{XAlphaMode, XDimension, XSimulationCondition, XSimulationSpace};

pub type TimeVec2 = (f32, Vec2);
pub type TimeColor = (f32, HdrColor);

#[derive(Debug, Clone, PartialEq)]
pub enum XError
{
    UnsupportedScalarType(String),
    UnsupportedVectorType(String),
    UnsupportedValueType(String),
    UnknownBuiltInOperator(String),
    UnknownUnaryOperator(String),
    UnknownBinaryOperator(String),
    ExpressionNotFound(String),
    UnsupportedPropertyType(String),
    UnsupportedModifierType(String),
    UnsupportedAttributeType(String),
    UnknownAttribute(String),
}

impl std::fmt::Display for XError
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result
    {
        match self {
            XError::UnsupportedScalarType(msg) => {
                write!(f, "Unsupported scalar type: {}", msg)
            }
            XError::UnsupportedVectorType(msg) => {
                write!(f, "Unsupported vector type: {}", msg)
            }
            XError::UnsupportedValueType(msg) => {
                write!(f, "Unsupported value type: {}", msg)
            }
            XError::UnknownBuiltInOperator(msg) => {
                write!(f, "Unknown built-in operator: {}", msg)
            }
            XError::UnknownUnaryOperator(msg) => {
                write!(f, "Unknown unary operator: {}", msg)
            }
            XError::UnknownBinaryOperator(msg) => {
                write!(f, "Unknown binary operator: {}", msg)
            }
            XError::ExpressionNotFound(msg) => write!(f, "Expression not found: {}", msg),
            XError::UnsupportedPropertyType(msg) => {
                write!(f, "Unsupported property type: {}", msg)
            }
            XError::UnsupportedModifierType(msg) => {
                write!(f, "Unsupported modifier type: {}", msg)
            }
            XError::UnsupportedAttributeType(msg) => {
                write!(f, "Unsupported attribute type: {}", msg)
            }
            XError::UnknownAttribute(msg) => {
                write!(f, "Unknown attribute: {}", msg)
            }
        }
    }
}

impl std::error::Error for XError {}

fn reflected_expr_handle(reflect: &dyn PartialReflect, field: &str) -> Result<ExprHandle, XError>
{
    let ReflectRef::Struct(s) = reflect.reflect_ref() else {
        return Err(XError::UnsupportedModifierType(format!(
            "Expected reflected struct for field '{}'",
            field
        )));
    };
    s.field(field)
        .and_then(|value| value.try_downcast_ref::<ExprHandle>())
        .copied()
        .ok_or_else(|| {
            XError::ExpressionNotFound(format!("Missing reflected ExprHandle '{}'", field))
        })
}

/// Converter for editor models to Hanabi.
pub struct ToHanabi;

impl ToHanabi
{
    pub fn effect_asset(state: &AssetState) -> Result<EffectAsset, XError>
    {
        let mut module = Module::default();

        // Register properties in module before converting expressions that reference them
        for entry in &state.properties {
            let value = Self::property_value(&entry.value);
            if module.get_property_by_name(entry.key.as_ref()).is_none() {
                module.add_property(entry.key.to_string(), value);
            }
        }

        // Create spawner
        let spawner = Self::create_spawner(state)?;

        // Convert init modifiers
        let init_modifiers: Result<Vec<_>, _> = state
            .init_modifiers
            .iter()
            .map(|modifier| Self::init_modifier(modifier, &mut module))
            .collect();
        let init_modifiers = init_modifiers?;

        // Convert update modifiers
        let mut update_modifiers = Vec::new();
        for modifier in &state.update_modifiers {
            if let Ok(converted_modifier) = Self::update_modifier(modifier, &mut module) {
                update_modifiers.push(converted_modifier);
            }
        }

        // Convert force fields to ConformToSphereModifier entries
        for source in &state.force_fields {
            let conform_modifier = Self::conform_to_sphere_modifier(source, &mut module)?;
            update_modifiers.push(conform_modifier);
        }

        // Convert render modifiers
        let render_modifiers: Result<Vec<_>, _> = state
            .render_modifiers
            .iter()
            .map(|modifier| Self::render_modifier(modifier, &mut module))
            .collect();
        let mut all_render_modifiers = render_modifiers?;

        // Add color over time modifier if we have color keyframes
        if !state.color_over_time.is_empty() {
            let mut gradient = Gradient::new();
            for &(t, ref color) in &state.color_over_time {
                let vec4_color = Vec4::new(
                    color.r() * color.i(),
                    color.g() * color.i(),
                    color.b() * color.i(),
                    color.a(),
                );
                gradient.add_key(t, vec4_color);
            }
            all_render_modifiers
                .push(Box::new(ColorOverLifetimeModifier::new(gradient)) as Box<dyn RenderModifier>);
        }

        // Add size over time modifier if we have size keyframes
        if !state.size_over_time.is_empty() {
            let mut gradient = Gradient::new();
            for &(t, size) in &state.size_over_time {
                gradient.add_key(t, Vec3::new(size.x, size.y, 1.0));
            }
            all_render_modifiers.push(Box::new(SizeOverLifetimeModifier {
                gradient,
                screen_space_size: false,
            }) as Box<dyn RenderModifier>);
        }

        // Resolve alpha mode before moving module into EffectAsset
        let alpha_mode = match state.alpha_mode {
            XAlphaMode::Blend => AlphaMode::Blend,
            XAlphaMode::Premultiply => AlphaMode::Premultiply,
            XAlphaMode::Add => AlphaMode::Add,
            XAlphaMode::Multiply => AlphaMode::Multiply,
            XAlphaMode::Mask => AlphaMode::Mask(module.lit(0.5_f32)),
            XAlphaMode::Opaque => AlphaMode::Opaque,
        };

        // Build the effect asset
        let capacity = state.capacity.max(1) as u32;
        let mut effect = EffectAsset::new(capacity, spawner, module)
            .with_name(state.name.clone())
            .with_simulation_space(state.simulation_space.into())
            .with_simulation_condition(state.simulation_condition.into())
            .with_alpha_mode(alpha_mode)
            .with_motion_integration(MotionIntegration::default());
        effect.z_layer_2d = state.z_layer_2d;

        for modifier in init_modifiers {
            effect = effect.add_modifier(ModifierContext::Init, modifier);
        }
        for modifier in update_modifiers {
            effect = effect.add_modifier(ModifierContext::Update, modifier);
        }
        for modifier in all_render_modifiers {
            effect = effect.add_render_modifier(modifier);
        }

        Ok(effect)
    }

    fn create_spawner(state: &AssetState) -> Result<SpawnerSettings, XError>
    {
        let spawner_data = &state.spawner;

        let num_particles_value = if spawner_data.num_particles < 0.0 {
            1.0
        } else {
            spawner_data.num_particles
        };
        let num_particles = CpuValue::Single(num_particles_value);

        let spawn_time_value = if spawner_data.spawn_time < 0.0 {
            0.0
        } else {
            spawner_data.spawn_time
        };
        let spawn_time = CpuValue::Single(spawn_time_value);

        let spawner = if spawner_data.cycle_count == 1 || spawner_data.period.is_infinite() {
            SpawnerSettings::once(num_particles)
        } else {
            let period_value = if spawner_data.period <= 0.0 {
                1.0
            } else {
                spawner_data.period
            };
            let period = CpuValue::Single(period_value);

            if (period_value - spawn_time_value).abs() < f32::EPSILON {
                SpawnerSettings::rate(num_particles)
            } else if spawn_time_value < f32::EPSILON {
                SpawnerSettings::burst(num_particles, period)
            } else {
                SpawnerSettings::new(num_particles, spawn_time, period, spawner_data.cycle_count)
            }
        };

        Ok(spawner
            .with_emit_on_start(spawner_data.starts_immediately)
            .with_starts_active(spawner_data.starts_active))
    }

    fn property_value(value: &KeyValue) -> Value
    {
        match value {
            KeyValue::Float(f) => Value::Scalar(ScalarValue::Float(*f)),
            KeyValue::Integer(i) => Value::Scalar(ScalarValue::Int(*i)),
            KeyValue::Vec2(v) => Value::Vector((*v).into()),
            KeyValue::Vec3(v) => Value::Vector((*v).into()),
            KeyValue::Color(color) => {
                let vec4 = Vec4::new(
                    color.r() * color.i(),
                    color.g() * color.i(),
                    color.b() * color.i(),
                    color.a(),
                );
                Value::Vector(vec4.into())
            }
        }
    }

    fn init_modifier(modifier: &XInitModifier, module: &mut Module)
    -> Result<BoxedModifier, XError>
    {
        match modifier {
            XInitModifier::XSetPositionCircle(m) => {
                let center = Self::convert_expr(&m.center, module)?;
                let axis = Self::convert_expr(&m.axis, module)?;
                let radius = Self::convert_expr(&m.radius, module)?;
                let dimension = Self::convert_dimension(&m.dimension);

                Ok(Box::new(SetPositionCircleModifier {
                    center,
                    axis,
                    radius,
                    dimension,
                }))
            }
            XInitModifier::XSetPositionSphere(m) => {
                let center = Self::convert_expr(&m.center, module)?;
                let radius = Self::convert_expr(&m.radius, module)?;
                let dimension = Self::convert_dimension(&m.dimension);

                Ok(Box::new(SetPositionSphereModifier {
                    center,
                    radius,
                    dimension,
                }))
            }
            XInitModifier::XSetPositionCone3d(m) => {
                let height = Self::convert_expr(&m.height, module)?;
                let base_radius = Self::convert_expr(&m.base_radius, module)?;
                let top_radius = Self::convert_expr(&m.top_radius, module)?;
                let dimension = Self::convert_dimension(&m.dimension);

                Ok(Box::new(SetPositionCone3dModifier {
                    height,
                    base_radius,
                    top_radius,
                    dimension,
                }))
            }
            XInitModifier::XSetVelocityCircle(m) => {
                let center = Self::convert_expr(&m.center, module)?;
                let axis = Self::convert_expr(&m.axis, module)?;
                let speed = Self::convert_expr(&m.speed, module)?;

                Ok(Box::new(SetVelocityCircleModifier {
                    center,
                    axis,
                    speed,
                }))
            }
            XInitModifier::XSetVelocitySphere(m) => {
                let center = Self::convert_expr(&m.center, module)?;
                let speed = Self::convert_expr(&m.speed, module)?;

                Ok(Box::new(SetVelocitySphereModifier { center, speed }))
            }
            XInitModifier::XSetVelocityTangent(m) => {
                let origin = Self::convert_expr(&m.center, module)?;
                let axis = module.lit(Vec3::Y); // Default axis since editor model doesn't have axis
                let speed = Self::convert_expr(&m.speed, module)?;

                Ok(Box::new(SetVelocityTangentModifier {
                    origin,
                    axis,
                    speed,
                }))
            }
            XInitModifier::XSetAttribute(m) => {
                let attribute = Self::convert_attr(&m.attr)?;
                let value = Self::convert_expr(&m.value, module)?;

                Ok(Box::new(SetAttributeModifier::new(attribute, value)))
            }
        }
    }

    fn update_modifier(
        modifier: &XUpdateModifier,
        module: &mut Module,
    ) -> Result<BoxedModifier, XError>
    {
        match modifier {
            XUpdateModifier::XAccel(m) => Ok(Box::new(AccelModifier::new(Self::convert_expr(
                &m.accel, module,
            )?))),
            XUpdateModifier::XRadialAccel(m) => Ok(Box::new(RadialAccelModifier::new(
                Self::convert_expr(&m.origin, module)?,
                Self::convert_expr(&m.accel, module)?,
            ))),
            XUpdateModifier::XTangentAccel(m) => Ok(Box::new(TangentAccelModifier::new(
                Self::convert_expr(&m.origin, module)?,
                Self::convert_expr(&m.axis, module)?,
                Self::convert_expr(&m.accel, module)?,
            ))),
            XUpdateModifier::XLinearDrag(m) => Ok(Box::new(LinearDragModifier::new(
                Self::convert_expr(&m.drag, module)?,
            ))),
            XUpdateModifier::XSetAttribute(m) => Ok(Box::new(SetAttributeModifier::new(
                Self::convert_attr(&m.attr)?,
                Self::convert_expr(&m.value, module)?,
            ))),
        }
    }

    fn render_modifier(
        modifier: &XRenderModifier,
        module: &mut Module,
    ) -> Result<Box<dyn RenderModifier>, XError>
    {
        match modifier {
            XRenderModifier::XOrient(m) => {
                let mode = match m.mode {
                    XOrientMode::ParallelCameraDepthPlane => OrientMode::ParallelCameraDepthPlane,
                    XOrientMode::FaceCameraPosition => OrientMode::FaceCameraPosition,
                    XOrientMode::AlongVelocity => OrientMode::AlongVelocity,
                };
                Ok(Box::new(OrientModifier::new(mode)))
            }
            XRenderModifier::XParticleTexture(m) => {
                let slot_name = m.texture.slot_name();
                let texture_slot =
                    if let Some(idx) = module.texture_layout().get_slot_by_name(slot_name) {
                        idx as u32
                    } else {
                        module.add_texture_slot(slot_name, SlotDimension::D2);
                        (module.texture_layout().layout.len() - 1) as u32
                    };
                Ok(Box::new(ParticleTextureModifier {
                    texture_slot,
                    sample_mapping: ImageSampleMapping::Modulate,
                }))
            }
            XRenderModifier::XRound(m) => {
                Ok(Box::new(RoundModifier::constant(module, m.roundness)))
            }
        }
    }

    fn convert_expr(expr: &XExpr, module: &mut Module) -> Result<ExprHandle, XError>
    {
        match expr {
            XExpr::Lit(value) => {
                let hanabi_value = match value {
                    XValue::Float(f) => Value::Scalar(ScalarValue::Float(*f)),
                    XValue::Integer(i) => Value::Scalar(ScalarValue::Int(*i)),
                    XValue::Vec2(x, y) => Value::Vector(Vec2::new(*x, *y).into()),
                    XValue::Vec3(x, y, z) => Value::Vector(Vec3::new(*x, *y, *z).into()),
                };
                Ok(module.lit(hanabi_value))
            }
            XExpr::Attr(name) => {
                let attr = Self::convert_attr_by_name(name)?;
                Ok(module.attr(attr))
            }
            XExpr::Prop(name) => {
                let handle = module.get_property_by_name(name).ok_or_else(|| {
                    XError::UnsupportedPropertyType(format!("Unknown property: {}", name))
                })?;
                Ok(module.prop(handle))
            }
            XExpr::BuiltIn(op) => {
                let hanabi_op = match op {
                    XBuiltInOp::Time => BuiltInOperator::Time,
                    XBuiltInOp::DeltaTime => BuiltInOperator::DeltaTime,
                    XBuiltInOp::Rand => BuiltInOperator::Rand(ValueType::Scalar(ScalarType::Float)),
                    _ => {
                        return Err(XError::UnknownBuiltInOperator(format!(
                            "Unsupported built-in operator: {:?}",
                            op
                        )));
                    }
                };
                Ok(module.builtin(hanabi_op))
            }
            XExpr::Unary { op, expr } => {
                let inner = Self::convert_expr(expr, module)?;
                let hanabi_op = match op {
                    XUnaryOp::Abs => UnaryOperator::Abs,
                    XUnaryOp::All => UnaryOperator::All,
                    XUnaryOp::Any => UnaryOperator::Any,
                    XUnaryOp::Norm => UnaryOperator::Normalize,
                    XUnaryOp::Cos => UnaryOperator::Cos,
                    XUnaryOp::Sin => UnaryOperator::Sin,
                    XUnaryOp::Neg => {
                        return Err(XError::UnknownUnaryOperator(
                            "Neg not supported in Hanabi conversion".to_string(),
                        ));
                    }
                };
                Ok(module.unary(hanabi_op, inner))
            }
            XExpr::Binary { left, op, right } => {
                match op {
                    XBinaryOp::Vec2 => {
                        if let (Ok(x_val), Ok(y_val)) = (
                            Self::try_literal_scalar(left),
                            Self::try_literal_scalar(right),
                        ) {
                            return Ok(module.lit(Value::Vector(Vec2::new(x_val, y_val).into())));
                        }
                        let x_handle = Self::convert_expr(left, module)?;
                        let y_handle = Self::convert_expr(right, module)?;
                        return Ok(module.vec2(x_handle, y_handle));
                    }
                    XBinaryOp::Vec3 => {
                        if let XExpr::Binary {
                            left: vec2_left,
                            op: XBinaryOp::Vec2,
                            right: vec2_right,
                        } = &**left
                        {
                            if let (Ok(x_val), Ok(y_val), Ok(z_val)) = (
                                Self::try_literal_scalar(vec2_left),
                                Self::try_literal_scalar(vec2_right),
                                Self::try_literal_scalar(right),
                            ) {
                                return Ok(module
                                    .lit(Value::Vector(Vec3::new(x_val, y_val, z_val).into())));
                            }
                            let x_handle = Self::convert_expr(vec2_left, module)?;
                            let y_handle = Self::convert_expr(vec2_right, module)?;
                            let z_handle = Self::convert_expr(right, module)?;
                            return Ok(module.vec3(x_handle, y_handle, z_handle));
                        } else {
                            return Err(XError::UnknownBinaryOperator(
                                "Vec3 requires nested Vec2 structure".to_string(),
                            ));
                        }
                    }
                    _ => {}
                }

                let left_handle = Self::convert_expr(left, module)?;
                let right_handle = Self::convert_expr(right, module)?;
                let hanabi_op = match op {
                    XBinaryOp::Add => BinaryOperator::Add,
                    XBinaryOp::Sub => BinaryOperator::Sub,
                    XBinaryOp::Mul => BinaryOperator::Mul,
                    XBinaryOp::Div => BinaryOperator::Div,
                    XBinaryOp::Lt => BinaryOperator::LessThan,
                    XBinaryOp::Lte => BinaryOperator::LessThanOrEqual,
                    XBinaryOp::Ge => BinaryOperator::GreaterThan,
                    XBinaryOp::Gte => BinaryOperator::GreaterThanOrEqual,
                    XBinaryOp::Min => BinaryOperator::Min,
                    XBinaryOp::Max => BinaryOperator::Max,
                    XBinaryOp::Dot => BinaryOperator::Dot,
                    XBinaryOp::Cross => BinaryOperator::Cross,
                    XBinaryOp::Vec2 | XBinaryOp::Vec3 => {
                        unreachable!("Vec2 and Vec3 are handled above")
                    }
                    XBinaryOp::Eq => {
                        return Err(XError::UnknownBinaryOperator(
                            "Eq not supported in Hanabi conversion".to_string(),
                        ));
                    }
                    XBinaryOp::Neq => {
                        return Err(XError::UnknownBinaryOperator(
                            "Neq not supported in Hanabi conversion".to_string(),
                        ));
                    }
                };
                Ok(module.binary(hanabi_op, left_handle, right_handle))
            }
        }
    }

    fn try_literal_scalar(expr: &XExpr) -> Result<f32, XError>
    {
        match expr {
            XExpr::Lit(XValue::Float(f)) => Ok(*f),
            XExpr::Lit(XValue::Integer(i)) => Ok(*i as f32),
            _ => Err(XError::ExpressionNotFound(
                "Expected scalar literal expression".to_string(),
            )),
        }
    }

    fn convert_dimension(dimension: &XDimension) -> ShapeDimension
    {
        match dimension {
            XDimension::Surface => ShapeDimension::Surface,
            XDimension::Volume => ShapeDimension::Volume,
        }
    }

    fn convert_attr(attr: &XAttr) -> Result<Attribute, XError>
    {
        match attr {
            XAttr::Position => Ok(Attribute::POSITION),
            XAttr::Velocity => Ok(Attribute::VELOCITY),
            XAttr::Age => Ok(Attribute::AGE),
            XAttr::Lifetime => Ok(Attribute::LIFETIME),
            XAttr::Color => Ok(Attribute::COLOR),
            XAttr::Alpha => Ok(Attribute::ALPHA),
            XAttr::Size => Ok(Attribute::SIZE),
            XAttr::Size2 => Ok(Attribute::SIZE2),
            XAttr::AxisX => Ok(Attribute::AXIS_X),
            XAttr::AxisY => Ok(Attribute::AXIS_Y),
            XAttr::AxisZ => Ok(Attribute::AXIS_Z),
        }
    }

    fn convert_attr_by_name(name: &str) -> Result<Attribute, XError>
    {
        match name {
            "position" => Ok(Attribute::POSITION),
            "velocity" => Ok(Attribute::VELOCITY),
            "age" => Ok(Attribute::AGE),
            "lifetime" => Ok(Attribute::LIFETIME),
            "color" => Ok(Attribute::COLOR),
            "alpha" => Ok(Attribute::ALPHA),
            "size" => Ok(Attribute::SIZE),
            "size2" => Ok(Attribute::SIZE2),
            "axis_x" => Ok(Attribute::AXIS_X),
            "axis_y" => Ok(Attribute::AXIS_Y),
            "axis_z" => Ok(Attribute::AXIS_Z),
            _ => Err(XError::UnknownAttribute(name.to_string())),
        }
    }

    fn conform_to_sphere_modifier(
        source: &XForceFieldSource,
        module: &mut Module,
    ) -> Result<BoxedModifier, XError>
    {
        let origin = Self::convert_expr(&source.origin, module)?;
        let radius = Self::convert_expr(&source.radius, module)?;
        let influence_dist = Self::convert_expr(&source.influence_dist, module)?;
        let attraction_accel = Self::convert_expr(&source.attraction_accel, module)?;
        let max_attraction_speed = Self::convert_expr(&source.max_attraction_speed, module)?;
        let shell_half_thickness = source
            .shell_half_thickness
            .as_ref()
            .map(|e| Self::convert_expr(e, module))
            .transpose()?;
        let sticky_factor = source
            .sticky_factor
            .as_ref()
            .map(|e| Self::convert_expr(e, module))
            .transpose()?;

        Ok(Box::new(ConformToSphereModifier {
            origin,
            radius,
            influence_dist,
            attraction_accel,
            max_attraction_speed,
            shell_half_thickness,
            sticky_factor,
        }))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AssetState
{
    pub name:                 String,
    pub capacity:             i32,
    pub z_layer_2d:           f32,
    pub simulation_space:     XSimulationSpace,
    pub simulation_condition: XSimulationCondition,
    pub alpha_mode:           XAlphaMode,

    pub spawner: SpawnerData,

    pub size_over_time:  Vec<TimeVec2>,
    pub color_over_time: Vec<TimeColor>,

    pub init_modifiers:   Vec<XInitModifier>,
    pub update_modifiers: Vec<XUpdateModifier>,
    pub render_modifiers: Vec<XRenderModifier>,

    pub force_fields: Vec<XForceFieldSource>,

    pub properties: Vec<KeyValueEntry>,
}

/// Converter for Hanabi to editor models.
pub struct FromHanabi;

impl FromHanabi
{
    pub fn asset_state(asset: &EffectAsset) -> Result<AssetState, XError>
    {
        let spawner = &asset.spawner;
        let num_particles = spawner.count().range()[0];
        let spawn_time = spawner.spawn_duration().range()[0];
        let period = spawner.period().range()[0];
        let module = asset.module();

        let properties = asset
            .properties()
            .iter()
            .filter_map(|prop| Self::prop(prop).ok())
            .collect();

        let init_modifiers = asset
            .init_modifiers()
            .filter_map(|modifier| Self::init_modifier(modifier, module).ok())
            .collect();

        // Extract update modifiers and conform-to-sphere force fields
        let mut update_modifiers = Vec::new();
        let mut force_fields: Vec<XForceFieldSource> = Vec::new();

        for modifier in asset.update_modifiers() {
            if let Ok(Some(source)) = Self::extract_force_field_source(modifier, module) {
                force_fields.push(source);
            } else if let Ok(converted_modifier) = Self::update_modifier(modifier, module) {
                update_modifiers.push(converted_modifier);
            }
        }

        // Extract render modifiers and populate size_over_time and color_over_time
        let mut size_over_time = Vec::new();
        let mut color_over_time = Vec::new();
        let mut render_modifiers = Vec::new();

        for modifier in asset.render_modifiers() {
            if let Ok(orient_modifier) = Self::render_modifier_from_hanabi(modifier, module) {
                render_modifiers.push(orient_modifier);
            } else if let Ok((color_keys, size_keys)) = Self::render_modifier_legacy(modifier) {
                color_over_time.extend(color_keys);
                size_over_time.extend(size_keys);
            }
        }

        Ok(AssetState {
            name: asset.name.clone(),
            capacity: asset.capacity() as i32,
            z_layer_2d: asset.z_layer_2d,
            simulation_space: asset.simulation_space.into(),
            simulation_condition: asset.simulation_condition.into(),
            alpha_mode: (&asset.alpha_mode).into(),

            spawner: SpawnerData {
                num_particles,
                spawn_time,
                period,
                cycle_count: spawner.cycle_count(),
                starts_active: spawner.starts_active(),
                starts_immediately: spawner.emits_on_start(),
            },

            size_over_time,
            color_over_time,

            init_modifiers,
            update_modifiers,
            render_modifiers,

            force_fields,

            properties,
        })
    }

    fn prop(prop: &Property) -> Result<KeyValueEntry, XError>
    {
        let prop_value = prop.default_value();
        let key_value = match prop_value {
            &Value::Scalar(scalar) => match scalar {
                ScalarValue::Float(f) => Ok(KeyValue::Float(f)),
                ScalarValue::Int(i) => Ok(KeyValue::Integer(i)),
                ScalarValue::Bool(b) => Ok(KeyValue::Integer(if b { 1 } else { 0 })),
                _ => Err(XError::UnsupportedPropertyType(format!(
                    "Scalar type: {:?}",
                    scalar
                ))),
            },
            &Value::Vector(vector) => match vector.vector_type() {
                VectorType::VEC2F => {
                    let values = vector.get_all::<f32>();
                    Ok(KeyValue::Vec2(Vec2::new(values[0], values[1])))
                }
                VectorType::VEC3F => {
                    let values = vector.get_all::<f32>();
                    Ok(KeyValue::Vec3(Vec3::new(values[0], values[1], values[2])))
                }
                VectorType::VEC4F => {
                    let values = vector.get_all::<f32>();
                    Ok(KeyValue::Color(HdrColor::new(
                        values[0], values[1], values[2], values[3], 1.0,
                    )))
                }
                _ => Err(XError::UnsupportedPropertyType(format!(
                    "Vector type: {:?}",
                    vector.vector_type()
                ))),
            },
            _ => Err(XError::UnsupportedPropertyType(format!(
                "Value type: {:?}",
                prop_value
            ))),
        }?;

        Ok(KeyValueEntry::new(prop.name().to_string(), key_value))
    }

    fn expr_from_handle(handle: ExprHandle, m: &Module) -> Result<XExpr, XError>
    {
        let expr = m
            .get(handle)
            .ok_or_else(|| XError::ExpressionNotFound(format!("Handle {:?}", handle)))?;
        Self::xepr(expr, m)
    }

    fn init_modifier(modifier: &dyn Modifier, m: &Module) -> Result<XInitModifier, XError>
    {
        if !modifier.context().contains(ModifierContext::Init) {
            return Err(XError::UnsupportedModifierType(
                "Not an init modifier".to_string(),
            ));
        }

        let reflect = modifier.as_reflect();
        if let Some(c) = reflect.downcast_ref::<SetPositionCircleModifier>() {
            Ok(XInitModifier::XSetPositionCircle(
                XSetPositionCircleModifier {
                    center:    Self::expr_from_handle(c.center, m)?,
                    axis:      Self::expr_from_handle(c.axis, m)?,
                    radius:    Self::expr_from_handle(c.radius, m)?,
                    dimension: Self::convert_shape_dimension(c.dimension),
                },
            ))
        } else if let Some(s) = reflect.downcast_ref::<SetPositionSphereModifier>() {
            Ok(XInitModifier::XSetPositionSphere(
                XSetPositionSphereModifier {
                    center:    Self::expr_from_handle(s.center, m)?,
                    radius:    Self::expr_from_handle(s.radius, m)?,
                    dimension: Self::convert_shape_dimension(s.dimension),
                },
            ))
        } else if let Some(c) = reflect.downcast_ref::<SetPositionCone3dModifier>() {
            Ok(XInitModifier::XSetPositionCone3d(
                XSetPositionCone3dModifier {
                    height:      Self::expr_from_handle(c.height, m)?,
                    base_radius: Self::expr_from_handle(c.base_radius, m)?,
                    top_radius:  Self::expr_from_handle(c.top_radius, m)?,
                    dimension:   Self::convert_shape_dimension(c.dimension),
                },
            ))
        } else if let Some(v) = reflect.downcast_ref::<SetVelocityCircleModifier>() {
            Ok(XInitModifier::XSetVelocityCircle(
                XSetVelocityCircleModifier {
                    center: Self::expr_from_handle(v.center, m)?,
                    axis:   Self::expr_from_handle(v.axis, m)?,
                    speed:  Self::expr_from_handle(v.speed, m)?,
                },
            ))
        } else if let Some(v) = reflect.downcast_ref::<SetVelocitySphereModifier>() {
            Ok(XInitModifier::XSetVelocitySphere(
                XSetVelocitySphereModifier {
                    center: Self::expr_from_handle(v.center, m)?,
                    speed:  Self::expr_from_handle(v.speed, m)?,
                },
            ))
        } else if let Some(v) = reflect.downcast_ref::<SetVelocityTangentModifier>() {
            Ok(XInitModifier::XSetVelocityTangent(
                XSetVelocityTangentModifier {
                    center: Self::expr_from_handle(v.origin, m)?,
                    speed:  Self::expr_from_handle(v.speed, m)?,
                },
            ))
        } else if let Some(a) = reflect.downcast_ref::<SetAttributeModifier>() {
            Ok(XInitModifier::XSetAttribute(XSetAttributeModifier {
                attr:  Self::attr(&a.attribute)?,
                value: Self::expr_from_handle(a.value, m)?,
            }))
        } else {
            Err(XError::UnsupportedModifierType(
                "Unknown init modifier type".to_string(),
            ))
        }
    }

    fn update_modifier(modifier: &dyn Modifier, m: &Module) -> Result<XUpdateModifier, XError>
    {
        if !modifier.context().contains(ModifierContext::Update) {
            return Err(XError::UnsupportedModifierType(
                "Not an update modifier".to_string(),
            ));
        }

        let reflect = modifier.as_reflect();
        if let Some(l) = reflect.downcast_ref::<LinearDragModifier>() {
            Ok(XUpdateModifier::XLinearDrag(XLinearDragModifier {
                drag: Self::expr_from_handle(l.drag, m)?,
            }))
        } else if let Some(a) = reflect.downcast_ref::<AccelModifier>() {
            let accel = reflected_expr_handle(a, "accel")?;
            Ok(XUpdateModifier::XAccel(XAccelModifier {
                accel: Self::expr_from_handle(accel, m)?,
            }))
        } else if let Some(r) = reflect.downcast_ref::<RadialAccelModifier>() {
            let origin = reflected_expr_handle(r, "origin")?;
            let accel = reflected_expr_handle(r, "accel")?;
            Ok(XUpdateModifier::XRadialAccel(XRadialAccelModifier {
                origin: Self::expr_from_handle(origin, m)?,
                accel:  Self::expr_from_handle(accel, m)?,
            }))
        } else if let Some(t) = reflect.downcast_ref::<TangentAccelModifier>() {
            let origin = reflected_expr_handle(t, "origin")?;
            let axis = reflected_expr_handle(t, "axis")?;
            let accel = reflected_expr_handle(t, "accel")?;
            Ok(XUpdateModifier::XTangentAccel(XTangentAccelModifier {
                origin: Self::expr_from_handle(origin, m)?,
                axis:   Self::expr_from_handle(axis, m)?,
                accel:  Self::expr_from_handle(accel, m)?,
            }))
        } else if let Some(attr_mod) = reflect.downcast_ref::<SetAttributeModifier>() {
            Ok(XUpdateModifier::XSetAttribute(XSetAttributeModifier {
                attr:  Self::attr(&attr_mod.attribute)?,
                value: Self::expr_from_handle(attr_mod.value, m)?,
            }))
        } else {
            Err(XError::UnsupportedModifierType(
                "Unknown update modifier type".to_string(),
            ))
        }
    }

    fn convert_shape_dimension(dimension: ShapeDimension) -> XDimension
    {
        match dimension {
            ShapeDimension::Surface => XDimension::Surface,
            ShapeDimension::Volume => XDimension::Volume,
        }
    }

    fn attr(attr: &Attribute) -> Result<XAttr, XError>
    {
        if *attr == Attribute::POSITION {
            Ok(XAttr::Position)
        } else if *attr == Attribute::VELOCITY {
            Ok(XAttr::Velocity)
        } else if *attr == Attribute::AGE {
            Ok(XAttr::Age)
        } else if *attr == Attribute::LIFETIME {
            Ok(XAttr::Lifetime)
        } else if *attr == Attribute::COLOR {
            Ok(XAttr::Color)
        } else if *attr == Attribute::ALPHA {
            Ok(XAttr::Alpha)
        } else if *attr == Attribute::SIZE {
            Ok(XAttr::Size)
        } else if *attr == Attribute::SIZE2 {
            Ok(XAttr::Size2)
        } else if *attr == Attribute::AXIS_X {
            Ok(XAttr::AxisX)
        } else if *attr == Attribute::AXIS_Y {
            Ok(XAttr::AxisY)
        } else if *attr == Attribute::AXIS_Z {
            Ok(XAttr::AxisZ)
        } else {
            Err(XError::UnknownAttribute(format!("{:?}", attr)))
        }
    }

    pub fn xepr(expr: &Expr, m: &Module) -> Result<XExpr, XError>
    {
        match expr {
            Expr::Literal(lit) => Self::convert_literal_value(&lit.value),
            Expr::Attribute(attr) => Ok(XExpr::Attr(attr.attr.name().to_string())),
            Expr::Property(prop) => {
                let property = m.get_property(prop.property).ok_or_else(|| {
                    XError::UnsupportedPropertyType(format!(
                        "Unknown property handle: {:?}",
                        prop.property
                    ))
                })?;
                Ok(XExpr::Prop(property.name().to_string()))
            }
            Expr::BuiltIn(builtin) => Ok(XExpr::BuiltIn(Self::convert_builtin_operator(
                &builtin.operator,
            )?)),
            Expr::Unary { op, expr } => {
                let inner_expr = m.get(*expr).ok_or_else(|| {
                    XError::ExpressionNotFound(format!("Unary expression handle {:?}", expr))
                })?;
                let converted_inner = Self::xepr(inner_expr, m)?;
                Ok(XExpr::unary(
                    Self::convert_unary_operator(*op)?,
                    converted_inner,
                ))
            }
            Expr::Binary { op, left, right } => {
                let left_expr = m.get(*left).ok_or_else(|| {
                    XError::ExpressionNotFound(format!("Binary left expression handle {:?}", left))
                })?;
                let right_expr = m.get(*right).ok_or_else(|| {
                    XError::ExpressionNotFound(format!(
                        "Binary right expression handle {:?}",
                        right
                    ))
                })?;
                let converted_left = Self::xepr(left_expr, m)?;
                let converted_right = Self::xepr(right_expr, m)?;
                Ok(XExpr::binary(
                    converted_left,
                    Self::convert_binary_operator(*op)?,
                    converted_right,
                ))
            }
            Expr::Ternary {
                op: TernaryOperator::Vec3,
                first,
                second,
                third,
            } => {
                let x = Self::expr_from_handle(*first, m)?;
                let y = Self::expr_from_handle(*second, m)?;
                let z = Self::expr_from_handle(*third, m)?;
                Ok(XExpr::binary(
                    XExpr::binary(x, XBinaryOp::Vec2, y),
                    XBinaryOp::Vec3,
                    z,
                ))
            }
            other => Err(XError::UnsupportedValueType(format!("{:?}", other))),
        }
    }

    fn convert_literal_value(lit: &Value) -> Result<XExpr, XError>
    {
        match lit {
            Value::Scalar(scalar) => match scalar {
                ScalarValue::Float(f) => Ok(XExpr::lit(*f)),
                ScalarValue::Int(i) => Ok(XExpr::lit(*i)),
                _ => Err(XError::UnsupportedScalarType(format!("{:?}", scalar))),
            },
            Value::Vector(vector) => match vector.vector_type() {
                VectorType::VEC2F => {
                    let values = vector.get_all::<f32>();
                    Ok(XExpr::lit(XValue::vec2(values[0], values[1])))
                }
                VectorType::VEC3F => {
                    let values = vector.get_all::<f32>();
                    Ok(XExpr::lit(XValue::vec3(values[0], values[1], values[2])))
                }
                _ => Err(XError::UnsupportedVectorType(format!(
                    "{:?}",
                    vector.vector_type()
                ))),
            },
            _ => Err(XError::UnsupportedValueType(format!("{:?}", lit))),
        }
    }

    fn convert_builtin_operator(op: &BuiltInOperator) -> Result<XBuiltInOp, XError>
    {
        match op {
            BuiltInOperator::Time => Ok(XBuiltInOp::Time),
            BuiltInOperator::DeltaTime => Ok(XBuiltInOp::DeltaTime),
            BuiltInOperator::Rand(_) => Ok(XBuiltInOp::Rand),
            _ => Err(XError::UnknownBuiltInOperator(format!("{:?}", op))),
        }
    }

    fn convert_unary_operator(op: UnaryOperator) -> Result<XUnaryOp, XError>
    {
        match op {
            UnaryOperator::Abs => Ok(XUnaryOp::Abs),
            UnaryOperator::All => Ok(XUnaryOp::All),
            UnaryOperator::Any => Ok(XUnaryOp::Any),
            UnaryOperator::Normalize => Ok(XUnaryOp::Norm),
            UnaryOperator::Cos => Ok(XUnaryOp::Cos),
            UnaryOperator::Sin => Ok(XUnaryOp::Sin),
            _ => Err(XError::UnknownUnaryOperator(format!("{:?}", op))),
        }
    }

    fn convert_binary_operator(op: BinaryOperator) -> Result<XBinaryOp, XError>
    {
        match op {
            BinaryOperator::Add => Ok(XBinaryOp::Add),
            BinaryOperator::Sub => Ok(XBinaryOp::Sub),
            BinaryOperator::Mul => Ok(XBinaryOp::Mul),
            BinaryOperator::Div => Ok(XBinaryOp::Div),
            BinaryOperator::LessThan => Ok(XBinaryOp::Lt),
            BinaryOperator::LessThanOrEqual => Ok(XBinaryOp::Lte),
            BinaryOperator::GreaterThan => Ok(XBinaryOp::Ge),
            BinaryOperator::GreaterThanOrEqual => Ok(XBinaryOp::Gte),
            BinaryOperator::Min => Ok(XBinaryOp::Min),
            BinaryOperator::Max => Ok(XBinaryOp::Max),
            BinaryOperator::Dot => Ok(XBinaryOp::Dot),
            BinaryOperator::Cross => Ok(XBinaryOp::Cross),
            BinaryOperator::Vec2 => Ok(XBinaryOp::Vec2),
            _ => Err(XError::UnknownBinaryOperator(format!("{:?}", op))),
        }
    }

    fn render_modifier_from_hanabi(
        rm: &dyn RenderModifier,
        m: &Module,
    ) -> Result<XRenderModifier, XError>
    {
        let reflect = rm.as_reflect();
        if let Some(o) = reflect.downcast_ref::<OrientModifier>() {
            let mode = match o.mode {
                OrientMode::ParallelCameraDepthPlane => XOrientMode::ParallelCameraDepthPlane,
                OrientMode::FaceCameraPosition => XOrientMode::FaceCameraPosition,
                OrientMode::AlongVelocity => XOrientMode::AlongVelocity,
            };
            Ok(XRenderModifier::XOrient(XOrientModifier { mode }))
        } else if let Some(pt) = reflect.downcast_ref::<ParticleTextureModifier>() {
            let layout = m.texture_layout();
            let slot_name = layout
                .layout
                .get(pt.texture_slot as usize)
                .map(|s| s.name.as_str())
                .unwrap_or("soft_glow");
            Ok(XRenderModifier::XParticleTexture(
                XParticleTextureModifier {
                    texture: XParticleTexture::from_slot_name(slot_name),
                },
            ))
        } else if let Some(r) = reflect.downcast_ref::<RoundModifier>() {
            let roundness = match m.get(r.roundness) {
                Some(Expr::Literal(lit)) => match lit.value {
                    Value::Scalar(ScalarValue::Float(f)) => f,
                    Value::Scalar(ScalarValue::Int(i)) => i as f32,
                    _ => 1.0,
                },
                _ => 1.0,
            };
            Ok(XRenderModifier::XRound(XRoundModifier { roundness }))
        } else {
            Err(XError::UnsupportedModifierType(
                "Unknown render modifier type".to_string(),
            ))
        }
    }

    fn render_modifier_legacy(
        rm: &dyn RenderModifier,
    ) -> Result<(Vec<TimeColor>, Vec<TimeVec2>), XError>
    {
        let reflect = rm.as_reflect();
        let mut color_keys = Vec::new();
        let mut size_keys = Vec::new();

        if let Some(c) = reflect.downcast_ref::<ColorOverLifetimeModifier>() {
            for key in c.gradient.keys() {
                let color = key.value;
                let max_rgb = color.x.max(color.y).max(color.z);

                let hdr_color = if max_rgb <= 1.0 {
                    HdrColor::new(color.x, color.y, color.z, color.w, 1.0)
                } else {
                    let intensity = max_rgb;
                    HdrColor::new(
                        color.x / max_rgb,
                        color.y / max_rgb,
                        color.z / max_rgb,
                        color.w,
                        intensity,
                    )
                };
                color_keys.push((key.ratio(), hdr_color));
            }
        } else if let Some(s) = reflect.downcast_ref::<SizeOverLifetimeModifier>() {
            for key in s.gradient.keys() {
                size_keys.push((key.ratio(), Vec2::new(key.value.x, key.value.y)));
            }
        } else {
            return Err(XError::UnsupportedModifierType(
                "Unknown render modifier type".to_string(),
            ));
        }

        Ok((color_keys, size_keys))
    }

    fn extract_force_field_source(
        modifier: &dyn Modifier,
        m: &Module,
    ) -> Result<Option<XForceFieldSource>, XError>
    {
        if let Some(conform) = modifier
            .as_reflect()
            .downcast_ref::<ConformToSphereModifier>()
        {
            Ok(Some(XForceFieldSource {
                origin:               Self::expr_from_handle(conform.origin, m)?,
                radius:               Self::expr_from_handle(conform.radius, m)?,
                influence_dist:       Self::expr_from_handle(conform.influence_dist, m)?,
                attraction_accel:     Self::expr_from_handle(conform.attraction_accel, m)?,
                max_attraction_speed: Self::expr_from_handle(conform.max_attraction_speed, m)?,
                shell_half_thickness: conform
                    .shell_half_thickness
                    .map(|h| Self::expr_from_handle(h, m))
                    .transpose()?,
                sticky_factor:        conform
                    .sticky_factor
                    .map(|h| Self::expr_from_handle(h, m))
                    .transpose()?,
            }))
        } else {
            Ok(None)
        }
    }
}

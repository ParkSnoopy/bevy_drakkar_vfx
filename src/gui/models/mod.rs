use bevy_hanabi::{AlphaMode, SimulationCondition, SimulationSpace};
use strum::{Display, EnumIter, EnumString};

pub mod attr;
pub mod color;
pub mod key_value;
pub mod modifier;
pub mod state;

#[derive(Clone, Debug, PartialEq, EnumIter, Display, EnumString, Default)]
pub enum XDimension
{
    #[default]
    Surface,
    Volume,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, EnumIter, Display, EnumString, Default)]
pub enum XSimulationSpace
{
    #[default]
    Global,
    Local,
}

impl From<SimulationSpace> for XSimulationSpace
{
    fn from(space: SimulationSpace) -> Self
    {
        match space {
            SimulationSpace::Global => Self::Global,
            SimulationSpace::Local => Self::Local,
            _ => Self::Global,
        }
    }
}

impl From<XSimulationSpace> for SimulationSpace
{
    fn from(space: XSimulationSpace) -> Self
    {
        match space {
            XSimulationSpace::Global => SimulationSpace::Global,
            XSimulationSpace::Local => SimulationSpace::Local,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, EnumIter, Display, EnumString, Default)]
pub enum XSimulationCondition
{
    #[default]
    WhenVisible,
    Always,
}

impl From<SimulationCondition> for XSimulationCondition
{
    fn from(condition: SimulationCondition) -> Self
    {
        match condition {
            SimulationCondition::WhenVisible => Self::WhenVisible,
            SimulationCondition::Always => Self::Always,
        }
    }
}

impl From<XSimulationCondition> for SimulationCondition
{
    fn from(condition: XSimulationCondition) -> Self
    {
        match condition {
            XSimulationCondition::WhenVisible => SimulationCondition::WhenVisible,
            XSimulationCondition::Always => SimulationCondition::Always,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, EnumIter, Display, EnumString, Default)]
pub enum XAlphaMode
{
    #[default]
    Blend,
    Premultiply,
    Add,
    Multiply,
    Mask,
    Opaque,
}

impl From<&AlphaMode> for XAlphaMode
{
    fn from(mode: &AlphaMode) -> Self
    {
        match mode {
            AlphaMode::Blend => Self::Blend,
            AlphaMode::Premultiply => Self::Premultiply,
            AlphaMode::Add => Self::Add,
            AlphaMode::Multiply => Self::Multiply,
            AlphaMode::Mask(_) => Self::Mask,
            AlphaMode::Opaque => Self::Opaque,
            _ => Self::Blend,
        }
    }
}

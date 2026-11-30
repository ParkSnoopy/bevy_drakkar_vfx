use std::sync::LazyLock;

use bevy::ecs::reflect::AppTypeRegistry;
use bevy_hanabi::{EffectAsset, register_modifiers};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

fn hanabi_type_registry() -> &'static AppTypeRegistry
{
    static REGISTRY: LazyLock<AppTypeRegistry> = LazyLock::new(|| {
        let registry = AppTypeRegistry::new_with_derived_types();
        register_modifiers(&registry);
        registry
    });
    &REGISTRY
}

pub fn serialize_effect_asset(asset: &EffectAsset) -> Result<String, ron::Error>
{
    let registry = hanabi_type_registry().read();
    asset.serialize(&registry)
}

pub fn deserialize_effect_asset(content: &str) -> Result<EffectAsset, ron::error::SpannedError>
{
    let registry = hanabi_type_registry().read();
    EffectAsset::deserialize(content, &registry)
}

mod effect_asset_serde
{
    use serde::de::Error as _;
    use serde::ser::Error as _;

    use super::*;

    pub fn serialize<S>(asset: &EffectAsset, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let ron = serialize_effect_asset(asset).map_err(S::Error::custom)?;
        serializer.serialize_str(&ron)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<EffectAsset, D::Error>
    where
        D: Deserializer<'de>,
    {
        let ron = String::deserialize(deserializer)?;
        deserialize_effect_asset(&ron).map_err(D::Error::custom)
    }
}

/// Messages that can be sent from external processes to the server
#[derive(Clone, Serialize, Deserialize)]
pub enum ServerCommandMessage
{
    Ping,
    OpenAsset
    {
        #[serde(with = "effect_asset_serde")]
        asset: EffectAsset,
    },
    OpenAssetFile
    {
        path: String,
    },
}

/// Responses sent back to clients
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ServerCommandResponse
{
    Ok,
    Error
    {
        message: String,
    },
}

#[cfg(test)]
mod tests
{
    use std::path::Path;

    use super::*;
    use crate::gui::models::state::{FromHanabi, ToHanabi};

    const VALID_ASSET_PATHS: &[&str] = &[
        "assets/default.hanabi.ron",
        "examples/01_bolt_2d.hanabi.ron",
        "examples/02_fire.hanabi.ron",
        "examples/03_fire_vortex_2d.hanabi.ron",
        "examples/04_sparks_fire_2d.hanabi.ron",
        "examples/05_sparks_magic_2d.hanabi.ron",
        "examples/06_fire_ring_2d.hanabi.ron",
        "examples/07_loot_aura_circle_2d.hanabi.ron",
        "examples/08_aura_2d.hanabi.ron",
        "examples/10_explosion_3d.hanabi.ron",
        "examples/11_magic_puff_3d.hanabi.ron",
        "examples/12_acid_pool_3d.hanabi.ron",
        "examples/13_windy_snow_3d.hanabi.ron",
        "examples/14_loot_beam_3d.hanabi.ron",
    ];

    #[test]
    fn bundled_assets_deserialize_and_roundtrip()
    {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        for rel in VALID_ASSET_PATHS {
            let path = root.join(rel);
            let content = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("Failed to read {}: {}", path.display(), e));
            let asset = deserialize_effect_asset(&content)
                .unwrap_or_else(|e| panic!("Failed to deserialize {}: {}", path.display(), e));

            let state = FromHanabi::asset_state(&asset)
                .unwrap_or_else(|e| panic!("FromHanabi failed for {}: {}", rel, e));
            let rebuilt = ToHanabi::effect_asset(&state)
                .unwrap_or_else(|e| panic!("ToHanabi failed for {}: {}", rel, e));
            let ron = serialize_effect_asset(&rebuilt)
                .unwrap_or_else(|e| panic!("Serialize failed for {}: {}", rel, e));
            let reparsed = deserialize_effect_asset(&ron)
                .unwrap_or_else(|e| panic!("Re-deserialize failed for {}: {}", rel, e));
            let reparsed_state = FromHanabi::asset_state(&reparsed)
                .unwrap_or_else(|e| panic!("Re-FromHanabi failed for {}: {}", rel, e));

            assert_eq!(
                state, reparsed_state,
                "State mismatch after round-trip for {}",
                rel
            );
        }
    }

    #[test]
    fn invalid_example_fails_to_deserialize()
    {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/09_error.hanabi.ron");
        let content = std::fs::read_to_string(&path).expect("read error example");
        assert!(deserialize_effect_asset(&content).is_err());
    }

    #[test]
    fn server_command_open_asset_json_roundtrip()
    {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/default.hanabi.ron");
        let content = std::fs::read_to_string(&path).expect("read default asset");
        let asset = deserialize_effect_asset(&content).expect("deserialize default asset");

        let msg = ServerCommandMessage::OpenAsset { asset };
        let json = serde_json::to_string(&msg).expect("serialize ServerCommandMessage");
        let decoded: ServerCommandMessage =
            serde_json::from_str(&json).expect("deserialize ServerCommandMessage");

        match decoded {
            ServerCommandMessage::OpenAsset {
                asset: decoded_asset,
            } => {
                assert_eq!(decoded_asset.name, "Untitled");
                assert_eq!(decoded_asset.capacity(), 1024);
            }
            _ => panic!("Expected OpenAsset variant"),
        }
    }
}

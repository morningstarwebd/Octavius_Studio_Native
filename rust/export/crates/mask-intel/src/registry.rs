use std::collections::{BTreeSet, HashMap};

use crate::asset::MaskAsset;
use crate::error::{MaskError, MaskResult};

/// Reference-based mask sharing.
///
/// A mask asset exists once; effects *bind* to it. Editing the asset therefore
/// reaches every consumer without copying JSON or re-running segmentation.
#[derive(Default)]
pub struct MaskRegistry {
    assets: HashMap<String, MaskAsset>,
    /// mask_id -> effect_ids
    consumers: HashMap<String, BTreeSet<String>>,
    /// effect_id -> mask_ids
    bindings: HashMap<String, BTreeSet<String>>,
}

impl MaskRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a new asset. Duplicate ids are rejected: identity must be
    /// stable, since keyframe tracks and cache keys reference it.
    pub fn register(&mut self, asset: MaskAsset) -> MaskResult<()> {
        if self.assets.contains_key(&asset.id) {
            return Err(MaskError::DuplicateAsset(asset.id));
        }
        self.assets.insert(asset.id.clone(), asset);
        Ok(())
    }

    pub fn asset(&self, mask_id: &str) -> Option<&MaskAsset> {
        self.assets.get(mask_id)
    }

    /// Mutate an asset and bump its revision so derived mattes invalidate.
    pub fn mutate<F>(&mut self, mask_id: &str, f: F) -> MaskResult<u64>
    where
        F: FnOnce(&mut MaskAsset),
    {
        let asset = self
            .assets
            .get_mut(mask_id)
            .ok_or_else(|| MaskError::UnknownAsset(mask_id.to_string()))?;
        f(asset);
        Ok(asset.bump_revision())
    }

    /// Bind an effect to a mask asset. Idempotent; binding twice is not an
    /// error because effect editors can re-open.
    pub fn bind(&mut self, mask_id: &str, effect_id: &str) -> MaskResult<()> {
        if !self.assets.contains_key(mask_id) {
            return Err(MaskError::UnknownAsset(mask_id.to_string()));
        }
        self.consumers
            .entry(mask_id.to_string())
            .or_default()
            .insert(effect_id.to_string());
        self.bindings
            .entry(effect_id.to_string())
            .or_default()
            .insert(mask_id.to_string());
        Ok(())
    }

    /// Remove one effect binding. Unbinding an unknown pair is a no-op.
    pub fn unbind(&mut self, mask_id: &str, effect_id: &str) {
        if let Some(set) = self.consumers.get_mut(mask_id) {
            set.remove(effect_id);
            if set.is_empty() {
                self.consumers.remove(mask_id);
            }
        }
        if let Some(set) = self.bindings.get_mut(effect_id) {
            set.remove(mask_id);
            if set.is_empty() {
                self.bindings.remove(effect_id);
            }
        }
    }

    /// Every effect that consumes the asset.
    pub fn consumers(&self, mask_id: &str) -> Vec<&str> {
        self.consumers
            .get(mask_id)
            .map(|s| s.iter().map(String::as_str).collect())
            .unwrap_or_default()
    }

    pub fn consumer_count(&self, mask_id: &str) -> usize {
        self.consumers.get(mask_id).map(BTreeSet::len).unwrap_or(0)
    }

    /// Every mask asset an effect consumes, in stable id order.
    pub fn bindings_for_effect(&self, effect_id: &str) -> Vec<&str> {
        self.bindings
            .get(effect_id)
            .map(|s| s.iter().map(String::as_str).collect())
            .unwrap_or_default()
    }

    /// Delete an asset only when nothing references it — deleting a shared
    /// mask would silently change other effects.
    pub fn remove(&mut self, mask_id: &str) -> MaskResult<MaskAsset> {
        if self.consumer_count(mask_id) > 0 {
            return Err(MaskError::AssetInUse(mask_id.to_string()));
        }
        let asset = self
            .assets
            .remove(mask_id)
            .ok_or_else(|| MaskError::UnknownAsset(mask_id.to_string()))?;
        self.consumers.remove(mask_id);
        Ok(asset)
    }

    pub fn len(&self) -> usize {
        self.assets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.assets.is_empty()
    }

    /// Assets whose source requires a neural backend (used by the preflight /
    /// capability planner to refuse unsupported projects explicitly).
    pub fn inference_dependents(&self) -> Vec<&str> {
        self.assets
            .values()
            .filter(|a| a.source.requires_inference())
            .map(|a| a.id.as_str())
            .collect()
    }
}

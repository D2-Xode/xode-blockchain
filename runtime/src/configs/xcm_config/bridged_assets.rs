//! Bridged-asset registry (XIP-Runtime-Hardening H1).
//!
//! XODE accepts an asset from another chain over XCM only if it is listed here, and mints it as the
//! local `Assets` id listed next to it. Before this list, every Asset Hub id `n` was minted as local
//! id `n`, so anyone could create local asset `n` first and hold its roles.
//!
//! Rule: one asset id, one reserve. A bridged id's reserve is the chain listed here, never XODE, so
//! XODE neither mints it from another chain nor sends it out as an asset of its own.
//!
//! Bridging a new Asset Hub asset: `force_create` it (it gets the next local id, see `NextAssetId`),
//! then add `(Asset Hub id, that local id)` to [`ASSET_HUB_ASSETS`] in a runtime upgrade.

/// Asset Hub's parachain id.
pub const ASSET_HUB_PARA_ID: u32 = 1000;

/// The index of Asset Hub's trust-backed `Assets` pallet.
pub const ASSET_HUB_ASSETS_PALLET: u8 = 50;

/// The local `Assets` id of DOT. Its reserve is the relay chain (`Location::parent()`).
pub const DOT_LOCAL_ID: u32 = 100_000_000;

/// `(Asset Hub asset id, local Assets id)` for every asset XODE accepts from Asset Hub.
///
/// The existing entries keep the ids they were bridged under; their roles are unchanged.
pub const ASSET_HUB_ASSETS: &[(u128, u32)] = &[
    // USDT
    (1984, 1984),
    // MPC
    (50_000_103, 50_000_103),
    // DON
    (50_000_111, 50_000_111),
];

/// The local id an Asset Hub asset is minted as, if XODE accepts it.
pub fn local_id_for_asset_hub(asset_hub_id: u128) -> Option<u32> {
    ASSET_HUB_ASSETS
        .iter()
        .find(|(remote, _)| *remote == asset_hub_id)
        .map(|(_, local)| *local)
}

/// Whether a local `Assets` id belongs to a bridged asset, whose reserve is another chain.
pub fn is_bridged(local_id: u32) -> bool {
    local_id == DOT_LOCAL_ID || ASSET_HUB_ASSETS.iter().any(|(_, local)| *local == local_id)
}

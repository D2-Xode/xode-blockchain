//! Tests for the bridged-asset registry and the XCM asset rules that use it (H1).

use super::{
    asset_matcher::MultiAssetMatcher,
    bridged_assets::{is_bridged, local_id_for_asset_hub, DOT_LOCAL_ID},
    trusted_reserve_assets::TrustedReserveAssets,
    XcmConfig,
};
use crate::Balance;
use frame_support::traits::ContainsPair;
use xcm::latest::prelude::*;
use xcm_executor::{
    traits::{MatchesFungibles, TransferType, XcmAssetTransfers},
    XcmExecutor,
};

const AMOUNT: Balance = 1_000_000;
const GEM: u32 = 1_000_000_001;
const USDC_ON_ASSET_HUB: u128 = 1337;

fn asset_hub() -> Location {
    Location::new(1, [Parachain(1000)])
}

fn hydration() -> Location {
    Location::new(1, [Parachain(2034)])
}

fn asset_hub_asset(id: u128) -> Asset {
    (Location::new(1, [Parachain(1000), PalletInstance(50), GeneralIndex(id)]), AMOUNT).into()
}

fn local_asset(id: u128) -> Asset {
    (Location::new(0, [PalletInstance(50), GeneralIndex(id)]), AMOUNT).into()
}

fn xon() -> Asset {
    (Location::here(), AMOUNT).into()
}

fn dot() -> Asset {
    (Location::parent(), AMOUNT).into()
}

fn matched(asset: &Asset) -> Option<(u32, Balance)> {
    MultiAssetMatcher::matches_fungibles(asset).ok()
}

#[test]
fn registry_lists_the_assets_already_bridged() {
    assert_eq!(local_id_for_asset_hub(1984), Some(1984));
    assert_eq!(local_id_for_asset_hub(50_000_103), Some(50_000_103));
    assert_eq!(local_id_for_asset_hub(50_000_111), Some(50_000_111));
    assert_eq!(local_id_for_asset_hub(USDC_ON_ASSET_HUB), None);
    assert!(is_bridged(1984));
    assert!(is_bridged(DOT_LOCAL_ID));
    assert!(!is_bridged(GEM));
}

#[test]
fn matcher_mints_registered_asset_hub_assets_only() {
    assert_eq!(matched(&asset_hub_asset(1984)), Some((1984, AMOUNT)));
    assert_eq!(matched(&asset_hub_asset(50_000_103)), Some((50_000_103, AMOUNT)));
    assert_eq!(matched(&asset_hub_asset(USDC_ON_ASSET_HUB)), None);
    assert_eq!(matched(&asset_hub_asset(DOT_LOCAL_ID as u128)), None);
    // Used to be truncated to u32, landing on 1984.
    assert_eq!(matched(&asset_hub_asset((1u128 << 32) + 1984)), None);
}

#[test]
fn matcher_maps_dot_from_the_relay_chain() {
    assert_eq!(matched(&dot()), Some((DOT_LOCAL_ID, AMOUNT)));
}

#[test]
fn matcher_maps_local_locations_to_xode_assets_only() {
    assert_eq!(matched(&local_asset(GEM as u128)), Some((GEM, AMOUNT)));
    // A bridged id under XODE's own location would make XODE its reserve.
    assert_eq!(matched(&local_asset(1984)), None);
    assert_eq!(matched(&local_asset(DOT_LOCAL_ID as u128)), None);
    // Used to be truncated to u32, landing on GEM.
    assert_eq!(matched(&local_asset((1u128 << 32) + GEM as u128)), None);
}

#[test]
fn each_asset_has_its_issuing_chain_as_reserve() {
    assert!(TrustedReserveAssets::contains(&asset_hub_asset(1984), &asset_hub()));
    assert!(!TrustedReserveAssets::contains(&asset_hub_asset(USDC_ON_ASSET_HUB), &asset_hub()));
    assert!(TrustedReserveAssets::contains(&dot(), &Location::parent()));
    assert!(!TrustedReserveAssets::contains(&asset_hub_asset(1984), &hydration()));
}

#[test]
fn no_other_chain_is_reserve_of_xode_assets() {
    assert!(!TrustedReserveAssets::contains(&local_asset(GEM as u128), &asset_hub()));
    assert!(!TrustedReserveAssets::contains(&local_asset(GEM as u128), &hydration()));
    assert!(!TrustedReserveAssets::contains(&xon(), &asset_hub()));
    assert!(!TrustedReserveAssets::contains(&xon(), &hydration()));
}

#[test]
fn pallet_xcm_transfer_types() {
    type Transfers = XcmExecutor<XcmConfig>;
    let transfer_type = |asset: &Asset, dest: &Location| Transfers::determine_for(asset, dest).ok();

    // USDT back to Asset Hub: Asset Hub holds the reserve, XODE burns.
    assert_eq!(transfer_type(&asset_hub_asset(1984), &asset_hub()), Some(TransferType::DestinationReserve));
    // USDT to Hydration goes through its reserve, Asset Hub.
    assert_eq!(
        transfer_type(&asset_hub_asset(1984), &hydration()),
        Some(TransferType::RemoteReserve(asset_hub().into())),
    );
    // XODE's own assets leave as local-reserve transfers. Before H1 these were destination-reserve
    // transfers: XODE burned them and the destination had nothing to release.
    assert_eq!(transfer_type(&local_asset(GEM as u128), &asset_hub()), Some(TransferType::LocalReserve));
    assert_eq!(transfer_type(&xon(), &asset_hub()), Some(TransferType::LocalReserve));
    assert_eq!(transfer_type(&xon(), &hydration()), Some(TransferType::LocalReserve));
    // An Asset Hub asset XODE doesn't accept has no known reserve, so it can't be sent.
    assert_eq!(transfer_type(&asset_hub_asset(USDC_ON_ASSET_HUB), &asset_hub()), None);
}

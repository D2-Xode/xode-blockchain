use super::bridged_assets::{local_id_for_asset_hub, ASSET_HUB_ASSETS_PALLET, ASSET_HUB_PARA_ID};
use frame_support::traits::ContainsPair;
use xcm::latest::prelude::*;

/// This struct defines trusted reserve assets for XCM transactions.
///
/// `contains(asset, origin)` answers "is `origin` the reserve of `asset`?". It is used both when
/// assets arrive (`ReserveAssetDeposited` is accepted only from the asset's reserve) and when
/// `pallet-xcm` picks a transfer type: a destination listed as the reserve gets a
/// destination-reserve transfer, in which XODE burns the asset and the destination releases it.
///
/// So only another chain's own assets belong here. XODE is the reserve of XON and of its local
/// `Assets`; listing another chain as their reserve made outbound transfers burn them on XODE, and
/// let that chain deposit them as if it held the reserve (H1).
pub struct TrustedReserveAssets;

impl ContainsPair<Asset, Location> for TrustedReserveAssets {
    fn contains(asset: &Asset, origin: &Location) -> bool {
        log::trace!(target: "xcm::contains_pair", "TrustedReserveAssets::contains - asset: {:?}, origin: {:?}", asset, origin);

        let result = match &origin {

            // Match the relay chain (parent) origin: the reserve of DOT.
            Location {
                parents: 1,
                interior: Junctions::Here,
            } if matches!(
                &asset.id,
                AssetId(Location {
                    parents: 1,
                    interior: Junctions::Here
                })
            ) => true,

            // Match a sibling parachain origin (e.g., AssetHub with ParaId 1000).
            Location {
                parents: 1,
                interior: Junctions::X1(parachain_junction),
            } => match parachain_junction.as_ref() {

                // Match AssetHub (parachain 1000) origin: the reserve of its own assets on the
                // bridged-asset registry.
                [Junction::Parachain(ASSET_HUB_PARA_ID)] => match &asset.id {
                    AssetId(Location {
                        parents: 1,
                        interior: Junctions::X3(asset_junctions),
                    }) => match asset_junctions.as_ref() {
                        [
                            Junction::Parachain(ASSET_HUB_PARA_ID),
                            Junction::PalletInstance(ASSET_HUB_ASSETS_PALLET),
                            Junction::GeneralIndex(asset_hub_id),
                        ] => local_id_for_asset_hub(*asset_hub_id).is_some(),
                        _ => false,
                    },

                    _ => false
                },

                // Match Hydration (parachain 2034) origin.
                [Junction::Parachain(2034)] => match &asset.id {

                    // Inbound: XCM assets (pallet-assets) from Hydration to Xode. No matcher maps
                    // these to a local asset yet, so they are trapped on arrival.
                    AssetId(Location {
                        parents: 1,
                        interior: Junctions::X3(asset_junctions),
                    }) if matches!(
                        asset_junctions.as_ref(),
                        [
                            Junction::Parachain(2034),
                            Junction::PalletInstance(51),
                            Junction::GeneralIndex(_)
                        ]
                    ) => true,

                    _ => false
                },

                _ => false
            },

            _ => false
        };

        log::trace!(target: "xcm::contains_pair", "TrustedReserveAssets::contains - asset: {:?}, origin: {:?} → result: {:?}", asset, origin, result);
        result
    }
}

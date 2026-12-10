//! Tests for the runtime migrations in `Migrations`.

use crate::{configs::TrustBackedAssetsInstance as Instance, *};
use frame_support::{
	assert_noop, assert_ok,
	traits::{fungible::Mutate, OnRuntimeUpgrade},
};
use pallet_assets::{Asset, AssetDetails, AssetStatus, NextAssetId};

/// The ids in `Assets` on XODE mainnet at block 5,777,130 (2026-12-10).
const MAINNET_IDS: [u32; 8] =
	[1984, 50_000_103, 50_000_111, 100_000_000, 1_000_000_001, 1_000_000_002, 1_000_000_003, 1_000_000_004];

fn account(byte: u8) -> AccountId {
	AccountId::from([byte; 32])
}

fn insert_asset(id: u32) {
	let owner = account(1);
	Asset::<Runtime, Instance>::insert(
		id,
		AssetDetails {
			owner: owner.clone(),
			issuer: owner.clone(),
			admin: owner.clone(),
			freezer: owner,
			supply: 0,
			deposit: 0,
			min_balance: 1,
			is_sufficient: false,
			accounts: 0,
			sufficients: 0,
			approvals: 0,
			status: AssetStatus::Live,
		},
	);
}

fn with_assets(ids: &[u32], test: impl FnOnce()) {
	sp_io::TestExternalities::default().execute_with(|| {
		ids.iter().copied().for_each(insert_asset);
		test()
	});
}

#[test]
fn next_asset_id_follows_the_highest_mainnet_id() {
	with_assets(&MAINNET_IDS, || {
		SetNextLocalAssetId::on_runtime_upgrade();
		assert_eq!(NextAssetId::<Runtime, Instance>::get(), Some(1_000_000_005));
	});
}

#[test]
fn next_asset_id_skips_an_id_taken_before_the_upgrade() {
	let mut ids = MAINNET_IDS.to_vec();
	ids.push(1_000_000_005);
	ids.push(2_000_000_000);
	with_assets(&ids, || {
		SetNextLocalAssetId::on_runtime_upgrade();
		assert_eq!(NextAssetId::<Runtime, Instance>::get(), Some(2_000_000_001));
	});
}

#[test]
fn next_asset_id_is_left_alone_once_set() {
	with_assets(&MAINNET_IDS, || {
		NextAssetId::<Runtime, Instance>::put(1_500_000_000);
		SetNextLocalAssetId::on_runtime_upgrade();
		assert_eq!(NextAssetId::<Runtime, Instance>::get(), Some(1_500_000_000));
	});
}

#[test]
fn next_asset_id_stays_unset_when_the_last_id_is_taken() {
	with_assets(&[1984, u32::MAX], || {
		SetNextLocalAssetId::on_runtime_upgrade();
		assert_eq!(NextAssetId::<Runtime, Instance>::get(), None);
	});
}

#[test]
fn create_takes_only_the_next_id_after_the_migration() {
	with_assets(&MAINNET_IDS, || {
		SetNextLocalAssetId::on_runtime_upgrade();
		let who = account(2);
		<Balances as Mutate<AccountId>>::set_balance(&who, 1_000 * UNIT);
		let create = |id: u32| {
			Assets::create(RuntimeOrigin::signed(who.clone()), id.into(), who.clone().into(), 1)
		};

		// Asset Hub USDC's id can no longer be squatted.
		assert_noop!(create(1337), pallet_assets::Error::<Runtime, Instance>::BadAssetId);
		assert_ok!(create(1_000_000_005));
		assert_eq!(NextAssetId::<Runtime, Instance>::get(), Some(1_000_000_006));
	});
}

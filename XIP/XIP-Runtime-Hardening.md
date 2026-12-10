# XIP: Runtime hardening before the financial build (Phase 0)

> **Security-sensitive.** This file describes weaknesses that are not fixed yet. Keep it off public
> branches until `spec_version` 17 ships; until then, share the roadmap
> (`XIP-Financial-Roadmap.md`) instead.

| | |
|---|---|
| Status | In progress: H1 implemented on branch `xrp-financial` (2026-12-10) |
| Created | 2026-12-07 |
| Base | `main` @ `cdf11d9`, `spec_version` 16 |
| Target | `spec_version` 17 |
| Parent | [`XIP-Financial-Roadmap.md`](XIP-Financial-Roadmap.md), Phase 0 |

Mainnet figures were read at XODE block 5,742,560 on 2026-12-07 (method: roadmap appendix A). Line
numbers refer to `cdf11d9`.

| # | Item | Severity | Size |
|---|---|---|---|
| H1 | Bridged-asset registry (roles of bridged assets unchanged) | Critical | 1–1.5 wk |
| H2 | Treasury block clock always returns 0 | High (cheap now) | 0.5 wk |
| H3 | The DEX uses DOT's location as the key for XON | Medium (cheap now) | 1 wk |
| H4 | XCM: free execution for any sibling; fees paid to a personal account; test weights | Medium | 1 wk |
| H5 | Unstable contract host functions in production; test pallet in production | Medium | 0.5 wk |
| H6 | No multisig or proxy; single-key roles; unanimous governance | High (operations) | 1 wk |
| H7 | Tests and benchmarks are off in CI | High (blocks new pallets) | 1.5–2 wk |
| H8 | Delegator fee share depends on list order | Medium (economics) | 0.5 wk |

## H1. Bridged-asset registry (critical)

**Evidence**

- `MultiAssetMatcher` maps every Asset Hub asset `(Parachain 1000, PalletInstance 50, GeneralIndex n)`
  to the local `Assets` id `n` (`runtime/src/configs/xcm_config/asset_matcher.rs:80`). The only
  exception is `n = 100_000_000`, the local DOT id (`:82`).
- `TrustedReserveAssets` trusts Asset Hub as the reserve for every `n`
  (`trusted_reserve_assets.rs:46`).
- Any signed account can create an `Assets` asset: `CreateOrigin = AsEnsureOriginWithArg<EnsureSigned>`
  (`configs/mod.rs:590`). `Assets.NextAssetId` is **not set** on mainnet, so `create` accepts any
  unused id. Asset Hub USDC is id 1337, which is unused on XODE.
- The assets already bridged (USDT 1984, MPC 50000103, DON 50000111, DOT 100000000) each have all four
  roles (owner, issuer, admin, freezer) on one account.
  - USDT's roles are on `XqEQ7FCBw7M2BTyrQjYcuzXgCWnw8XeNqQ8tpRJeHCvchFugE` ("ASSET_OWNER").
  - They were moved there from `XqE4zJRC…HqMBH` between blocks 5,576,259 and 5,700,000.

**Why it matters: id squatting.** Anyone can create a local asset with the id of an Asset Hub asset
that XODE hasn't bridged yet. Whatever is later bridged under that id is minted into their asset, and
they hold its roles:
- as issuer, they can mint units with no backing and send them back to Asset Hub as a reserve
  withdrawal, which is paid out of XODE's sovereign account, that is, out of other users' deposits;
- as admin or freezer, they can force-transfer or freeze holders' balances;
- wallets that assume "local id = Asset Hub id" would display the fake token as USDC.

**Decision (2026-12-07): roles stay where they are.**
- USDT 1984's roles stay with `ASSET_OWNER`, the account its holder controls. This XIP does not
  move them, and it doesn't move the roles of MPC, DON or DOT either.
- As a result, USDT's backing on XODE rests on a commitment rather than on the runtime: the role
  holder never mints 1984 (only XCM from Asset Hub creates it) and never force-transfers holders'
  balances.
- The vault's invariant I1 (supply on XODE ≤ backing on Asset Hub) monitors this.

**Fix**

1. **Registry.** Replace the "every `n`" rule in `MultiAssetMatcher` and `TrustedReserveAssets` with an
   explicit map from `(reserve location, remote id)` to local id. Start with 1984→1984,
   50000103→50000103 and 50000111→50000111, and keep DOT's special case. Assets with unregistered ids
   then fail to match and are trapped (recoverable with `PolkadotXcm.claim_assets`) instead of being
   minted into whatever local asset owns that id.
   - Keep the map in storage, managed by the Treasury Council (more than 2/3), so bridging a new asset
     doesn't need a runtime upgrade. A const list is an acceptable first step.
2. **`NextAssetId`.** Set it in a migration to one above the highest local id: currently
   1,000,000,005. New assets then get sequential ids, and nobody can choose an id that a wallet
   might confuse with an Asset Hub asset.
   - `force_create` enforces `NextAssetId` too (`pallet-assets` 48.1.0 `functions.rs:753`), so after
     this change local ids can no longer mirror Asset Hub ids. The registry in step 1 makes mirroring
     unnecessary: a new bridged asset gets the next local id plus a registry entry.
3. **Reserves of XODE's own assets (confirmed from the code on 2026-12-10).** `TrustedReserveAssets`
   names Asset Hub and Hydration as reserves for some of XODE's *own* assets (local `Assets` ids, and
   XON for Hydration) (`:37–44`, `:65–78`). Only XODE can be their reserve. `pallet-xcm` asks these
   rules first when it picks a transfer type (`XcmAssetTransfers::determine_for`, xcm-executor
   24.0.0), so:
   - sending a local asset to Asset Hub, or XON to Hydration, is a destination-reserve transfer: XODE
     burns the tokens and asks the destination to release them from XODE's sovereign account there,
     which holds none, so the sender loses them;
   - Asset Hub (and Hydration, once it has a channel to XODE) could deposit XODE's own assets as their
     reserve, and XODE would mint them.

   Remove those rules: XODE's own assets then leave as local-reserve transfers and come back as
   withdrawals, which need no reserve rule. Inbound assets from Hydration `(2034, 51, n)` stay trusted
   but unmatched, so they are trapped on arrival, as before.
4. **Exact matching.** The matcher cast `GeneralIndex` (`u128`) to the `u32` asset id with `as`, so an
   index above `u32::MAX` landed on another id. Convert with `u32::try_from` and refuse the rest. Also
   refuse bridged ids under XODE's own location `(0, [PalletInstance(50), GeneralIndex(n)])`: XODE
   isn't their reserve, so a transfer naming them fails on XODE before any funds move.

**Compatibility.** No asset ids or roles change. XODE-native assets sent to Asset Hub or Hydration
now arrive there as XODE-reserve assets (local reserve), which only works if the destination has
registered them; until then they are trapped there instead of being burned on XODE. Wallets that send
USDT as `(0, [PalletInstance(50), GeneralIndex(1984)])` instead of its Asset Hub location get an error.

**Implementation (2026-12-10, branch `xrp-financial`, not yet released).**
- `runtime/src/configs/xcm_config/bridged_assets.rs`: the registry as a const list (`ASSET_HUB_ASSETS`:
  1984, 50000103, 50000111) and `DOT_LOCAL_ID`. A storage map managed by the Treasury Council is the
  follow-up; until then, bridging a new asset needs a runtime upgrade.
- `asset_matcher.rs` and `trusted_reserve_assets.rs`: fix steps 1, 3 and 4.
- `lib.rs`: migration `SetNextLocalAssetId` (step 2). It sets `NextAssetId` to one above the highest id
  in use at upgrade time (1,000,000,005 on 2026-12-10), so an id created just before the upgrade can't
  block `create`; it does nothing if `NextAssetId` is already set. `spec_version` 17.
- Tests: `configs/xcm_config/tests.rs` (registry, matcher, reserves, and the transfer type `pallet-xcm`
  picks for each case) and `migration_tests.rs` (the migration, and `create` refusing any other id).
- The `try-runtime` build didn't compile on stable2512 (the `TryRuntime` API now takes
  `Block::LazyBlock`, and a `super::configs` path broke); fixed, so the migration's `post_upgrade`
  check can run against a mainnet snapshot (release plan, step 2).
- Verified: `cargo check` (native, and with `try-runtime`); the 12 new tests pass. Not yet: the Wasm
  build, try-runtime against a snapshot, and the round trip with Asset Hub on chopsticks or
  zombienet (tests below).

**USDT and the vault.** The only bridge that brings USDT to XODE is `xode-vault` (Ethereum and BSC to
XODE and back).
- It pays users out of a float of 1984 with `Assets.transfer_keep_alive`, topped up over XCM from
  Asset Hub, and it never mints (vault decision D2, confirmed 2026-11-24).
- 1984 is in the registry from the start, so top-ups and rebalancing over XCM keep working.

Coordinate two things with the vault:
- **Stale role holder.** Done on 2026-12-10: the vault's configs (local, staging, VM staging,
  production) and `chain-facts.md` name `XqEQ7FCB…`, and its Q22 records that the roles stay there.
- **Spec version.** The vault accepts only the spec versions listed in `allowedSpecVersions`. Add 17
  before this upgrade is enacted.

**Recommended practice (no runtime change).** Keep the `ASSET_OWNER` key on a hardware wallet or an
offline signer rather than in a browser extension. Whoever holds that key can mint 1984 and
force-transfer any holder's balance.

**Rule from now on: one asset id, one reserve.** Only XCM from Asset Hub creates 1984. Any future
bridge that mints, instead of paying from a float, gets its own asset id backed only by its own
reserve. If two reserves backed one asset, a withdrawal through either route could drain the reserve
behind the other.

**Tests.** With the XCM emulator or chopsticks:
- an unregistered Asset Hub id is trapped, not minted;
- a registered id is minted to the beneficiary;
- a reserve withdrawal back to Asset Hub burns on XODE and pays from the sovereign account;
- `create` with an arbitrary id fails with `BadAssetId`.

## H2. Treasury block clock always returns 0 (high; cheap now)

**Evidence**

- `pallet_treasury::Config::BlockNumberProvider = ()` (`configs/mod.rs:977`, added in the stable2512
  update).
- `impl BlockNumberProvider for ()` returns `0` (`sp-runtime` 45.0.0 `traits/mod.rs:2449`).
- `pallet-treasury` 44.0.0 uses that clock in `on_initialize` (`lib.rs:482`), `spend` (`:687`) and
  `payout` (`:765`).

**Effect**

- Spend periods never elapse, so `spend_funds` never runs. Approvals from `spend_local` never pay
  out, and `Burn` would never apply.
- `spend` entries never expire, because `expire_at > 0` is always true.
- A `spend` with `valid_from > 0` can never be paid out (`EarlyPayout`).
- Mainnet: the treasury holds 1,000,047 XON, with `SpendCount` 0, `ProposalCount` 0 and
  `LastSpendPeriod` 0. Nothing has been spent, so nothing needs migrating.

**Fix.** Use `cumulus_pallet_parachain_system::RelaychainDataProvider<Runtime>`, the clock `Vesting`
and `AssetVesting` already use; `System` would also work.
- On the first block after the upgrade, `on_initialize` sees many elapsed periods and calls
  `spend_funds` once. With no approvals and `Burn = ()`, that call moves nothing.
- Ship this before the treasury's first spend.

**Tests.** try-runtime on a mainnet snapshot; a unit test in which a spend with a future `valid_from`
pays out once that time is reached.

## H3. The DEX uses DOT's location as the key for XON (medium; cheap now)

**Evidence**

- `TokenLocation = Location::parent()` (`xcm_config/config.rs:51`).
- The AMM uses it as XON: `NativeAndNonPoolAssets` routes it to `Balances` (`TargetFromLeft`,
  `configs/mod.rs:689`), and it is also the `PoolLocator` first asset (`:745`) and the
  `PoolSetupFeeAsset` (`:754`).
- In XCM, `Location::parent()` means DOT: see `XcmPaymentApi` (`lib.rs:891`), `DynamicWeightTrader`
  and `TrustedReserveAssets`.
- The value was copied from Asset Hub, where the native token is DOT.
- Mainnet has one pool, keyed `(Location::parent(), (0, [PalletInstance 50, GeneralIndex 1984]))`
  (XON/USDT, 10 XON / 50 USDT), with one LP token.

**Why it matters.** Every Phase 1–4 feature that crosses from XCM into the DEX (fees in USDT, the XCM
`AssetExchanger`, the payment router, oracle feeds) would have to translate between two meanings of
the same location. One missed translation prices DOT as XON or the other way round. Integrators
already get different answers for `Location::parent()` from `AssetConversionApi` and from
`XcmPaymentApi`.

**Fix**

- Set `TokenLocation = Location::here()`.
- Migration:
  - re-key `AssetConversion::Pools`;
  - move both reserves from the old pool account to the new one (the account is derived from the pool
    id);
  - keep the LP token id.
- `AssetWaiting` has no records, so it has nothing to re-key. Update the benchmark helper
  (`configs/mod.rs:763`).

**Compatibility.** Wallets and scripts that pass `Location::parent()` for XON to `AssetConversion` or to
`AssetConversionApi` must switch to `Location::here()`. Coordinate with Xterium and call it out in
the release notes. Each pool created before this fix adds migration work.

## H4. XCM barrier, fee receiver, weights (medium)

1. **Free execution for any sibling.** The barrier lets `ParentOrTrustedSiblings` use
   `AllowExplicitUnpaidExecutionFrom` (`config.rs:155`), and that filter accepts *any* sibling
   parachain (`origin_filters.rs:23`). Together with `SafeCallFilter = Everything` (`config.rs:192`),
   any chain with a channel to XODE can execute XCM without paying, including `Transact` as its
   sovereign account.
   - Today only Asset Hub has an inbound channel, so exposure is small. Every channel we open for a
     payment corridor widens it.
   - Fix: allow unpaid execution only for the relay chain and its Executive plurality. Siblings pay.
2. **XCM fees go to a personal account.** `weight_trader.rs:186` hardcodes
   `5Fqc6tG16FcR4QLwknqs5sb9Pc6pqsNwtwcPh7fNKCaP4DJT`, which is
   `XqDp7YXZRTzbRUtHsKjMXJJTaXvp97Z8rRgMrST3VdAgNnfnF` in XODE format. It is not a pallet account. It
   holds about 30 XON and 0.42 USDT of collected fees.
   - Fix: deposit fees to the treasury, or route them through `DealWithFees`. This also stops the
     runtime from parsing an SS58 string on every XCM message.
   - USDT fees stay inside 1984's supply wherever they land, so backing is unaffected. The vault
     design (§1.2) names this collector account; update it when the receiver changes.
3. **Test weights.** `pallet_xcm::Config::WeightInfo = TestWeightInfo` (`config.rs:239`). Fix:
   benchmark real weights.
4. **Minor**
   - The XON fee is computed in `u64` (`weight_trader.rs:61`). It saturates once `ref_time` exceeds
     about 1.8×10⁹, which is almost every message, so XCM paid in XON is under-charged. Compute it in
     `u128`.
   - `XcmTeleportFilter = Everything` (`config.rs:224`) while `IsTeleporter = ()` (`:175`): users can
     lose assets by teleporting them to chains that won't accept the teleport. Set the filter to
     `Nothing`.
   - Verify that DOT transfers still work with the relay chain as DOT's reserve after Polkadot's Asset
     Hub migration. If they don't, accept DOT with Asset Hub as the reserve. XODE holds 1.246 DOT.

## H5. Unstable host functions and test pallets in production (medium)

- **Revive.** `UnsafeUnstableInterface = ConstBool<true>` (`configs/mod.rs:1193`). The comment above it
  (`:1192`) says it *disables* unsafe host functions; it enables them. `pallet-revive` 0.12.2 says
  "Do **not** set to `true` on production chains". Revive has 0 contracts on mainnet, so set it to
  `false` now at no cost.
- **Contracts.** The same flag is set to `true` (`configs/mod.rs:901`), and 21 contracts (7 code blobs)
  are deployed. Check whether any of that code uses `#[unstable]` host functions before turning it
  off, or leave it until `pallet-contracts` is retired in favour of Revive.
- **`RootTesting`** (`lib.rs:469`) is a Parity test pallet (root-only `fill_block`). Remove it and leave
  index 81 unused.
- **Randomness.** `DummyRandomness` (`configs/mod.rs:869`) hands contracts all-zero randomness.
  Document that contracts get no randomness, or remove the dependency.

## H6. Custody and governance (high for operations)

- **Single keys everywhere.**
  - Without `pallet_multisig` or `pallet_proxy`, every privileged account is a single key:
    - `XqEQ7FCB…` holds the USDT, MPC, DON, GEM and gXON roles;
    - `XqE4zJRC…` holds the DOT and HUG roles.
  - Fix:
    - add both pallets (XRPL's `SignerList` and regular key);
    - define proxy types: Any, NonTransfer, Governance and Assets now, Payments and Trading later;
    - offer multisig for other privileged accounts (treasury operations, future token issuers). The
      roles of USDT 1984 and the other bridged assets stay with their current holders (H1 decision).
  - Details go in `XIP-Runtime-Multisig-Proxy`.
- **Unanimity.**
  - The Technical Committee and the Treasury Council have 3 members each, and
    `EnsureProportionMoreThan<_, _, 2, 3>` (`configs/mod.rs:985`, `:1034`) needs *more than* 2 of 3,
    so all 3 must vote aye.
  - That covers root actions through `Whitelist`, `TxPause`, asset force operations and treasury
    spends. One unreachable member blocks an emergency pause.
  - Fix (decision D6): at least 5 members, and/or an emergency origin limited to `TxPause.pause` and
    freezes.
- **Document the governance powers.**
  - `AssetsForceOrigin` (the Treasury Council) can reassign any asset's roles through
    `force_asset_status`, then move holders' funds.
  - XRPL has nothing equivalent. Publish this in the trust model; Phase 2 policy tokens restrict it.

## H7. Engineering baseline (blocks new pallets)

- **CI.** Tests and clippy are commented out (`.github/workflows/ci.yml:34`, "due to some error
  detected in the code").
- **Local test run** on 2026-12-07 (`SKIP_WASM_BUILD=1 cargo test`): `orml-vesting` 19 passed,
  `pallet-asset-waiting` 9 passed, `pallet-xode-account-freezer` 18 passed,
  `pallet-xode-asset-vesting` 15 passed.
  - **The `pallet-xode-staking` test target does not compile.** Its mock lacks the associated types
    stable2512 added (`DisablingStrategy`, `Currency`, `KeyDeposit`, `DoneSlashHandler`, `ReserveData`,
    `Holder`, `BlockNumberProvider`, `WeightInfo`), and it calls the removed `pre_dispatch`. Because of
    this, `cargo test` for the workspace fails before running anything.
- **`runtime-benchmarks` build is broken in three places** (checked in source on 2026-12-07, not
  rebuilt):
  - `pallets/staking/src/benchmarking.rs:20` uses `<T as Config>::RuntimeEvent`, which `Config` no
    longer has;
  - `pallets/account-freezer/src/benchmarking.rs` doesn't import `frame_support::traits::Get`;
  - `AssetRate` and `Treasury` set `BenchmarkHelper = ()` (`configs/mod.rs:941`, `:975`), which needs
    `Location: FromEntropy`.

  `pallet-revive-fixtures` also needs `SKIP_PALLET_REVIVE_FIXTURES=1`.
- **Placeholder weights.**
  - Placeholder or test weights: `orml_vesting` (`WeightInfo = ()`, `configs/mod.rs:502`),
    `asset-vesting` (placeholders), and `pallet_xcm` (`TestWeightInfo`).
  - `WeightInfo = ()` for `timestamp`, `transaction-payment`, `parachain-system`, `message-queue`,
    `xcmp-queue`, `session` and `collator-selection`.
- **Zombienet.** The smoke test runs para 1000 against a stable2407 relay, without Asset Hub or XCM.
- **Toolchain.** The repo has no `rust-toolchain.toml`.

**Fix**
1. Repair the staking mock, then re-enable `cargo test` and clippy in CI.
2. Fix the three benchmark breakages, then benchmark vesting, asset-vesting and `pallet_xcm`.
3. Add a zombienet or chopsticks job with Asset Hub that moves USDT in and out.
4. Add try-runtime against a mainnet snapshot to the release checklist.
5. Pin the toolchain.

## H8. Delegator fee share depends on list order (medium; economics)

**Evidence.** In `ToAuthor` (`configs/mod.rs:239–256`), each delegator's share is computed from
`remaining_amount`, the fee left after earlier delegators were paid, instead of from the original fee.

**Effect**
- Payouts depend on where a delegator sits in the list. Example: commission 50%, two delegators with
  50% of the stake each.
  - The first delegator gets 25% of the fee, which is correct.
  - The second gets 18.75% instead of 25%.
  - The author keeps 56.25% instead of 50%.
- Shares are computed as whole percent (`Percent`), so a delegator with under 0.5% of a candidate's
  stake gets nothing.

**Fix.** Compute every share from the original amount with `Perbill::from_rational(stake, total_stake)`
(or `u128` rational math), pay the author the remainder, and add unit tests showing that the result
doesn't depend on order. XCM fees bypass this path entirely (H4 item 2).

## Release plan for spec 17

1. One runtime upgrade, with migrations for:
   - H1: set `NextAssetId` (`SetNextLocalAssetId`); the registry is code, and asset roles don't change;
   - H2: no state to migrate;
   - H3: the pool migration;
   - H5: remove `RootTesting` and its storage.
2. Before the upgrade: try-runtime on a fresh mainnet snapshot, and the chopsticks or zombienet XCM
   tests from H1 and H4.
3. Release notes in the `RELEASE_NOTES.md` format. The breaking change for integrators is the XON
   location in the DEX (H3). The registry (H1) changes which assets XCM accepts, and XODE's own assets
   now leave as local-reserve transfers.
4. Before enactment:
   - coordinate with Xterium (the XON location in the DEX; XCM transfers of XODE assets, H1);
   - coordinate with the USDT vault: add spec 17 to `allowedSpecVersions` (its I4 role holder was
     corrected on 2026-12-10).

# XIP: XRPL-style financial system for XODE (roadmap)

| | |
|---|---|
| Status | Draft for team review |
| Created | 2026-12-07 |
| Base | branch `xrp-financial` = `main` @ `cdf11d9`, `spec_version` 16 |
| Scope | `xode-runtime`: new pallets, configuration changes, runtime APIs; wallet and indexer integration |
| Companion | [`XIP-Runtime-Hardening.md`](XIP-Runtime-Hardening.md): Phase 0 in detail (security-sensitive) |

## 1. Summary

We want XODE to offer the financial building blocks that make the XRP Ledger (XRPL) useful for
payments and tokenized assets: tagged payments, cross-currency payments, escrow, checks, payment
channels, issuer-controlled tokens, an order-book DEX next to the AMM, credentials and price oracles.

We build them as **native FRAME pallets**, not smart contracts. XRPL is useful because these
primitives are part of the protocol: every wallet, exchange and issuer gets the same behaviour and
predictable fees. Some of the features also need protocol-level hooks that contracts can't reach:
paying fees in USDT, holder protections on every transfer path, routing across the AMM and the order
book, and XCM swaps.

XODE already has a solid base: `pallet-assets`, an XON-paired AMM (`pallet-asset-conversion`) with
governance-approved pools, USDT from Asset Hub over XCM, a multi-asset treasury, vesting, account
freezes, and ink!/EVM contracts.

Before we build on it, **Phase 0 must fix problems in the current runtime that a financial system
would inherit**: how bridged assets are registered, the treasury's block clock,
the DEX's key for XON, XCM fee handling, missing multisig, and tests and benchmarks that are switched
off in CI. Section 5 summarizes them; the hardening XIP has the evidence and fixes.

| Phase | Delivers | Size (engineer-weeks) |
|---|---|---|
| 0. Hardening | Bridged-asset registry, treasury and DEX fixes, multisig and proxy, CI tests and benchmarks | 6–8 |
| 1. Payments | Payments with destination tags, cross-currency payments, escrow, checks, fees payable in USDT | 8–12 |
| 2. Issued tokens and compliance | Token capability flags (freeze, clawback, require-auth, transfer fee), credentials, deposit authorization | 8–12 |
| 3. Markets | Order-book DEX, router across AMM and order book, permissioned order books | 12–18 |
| 4. Channels, oracles, interop | Payment channels, price oracle, XCM swaps through XODE, EVM precompiles | 8–12 |
| 5. Credit (optional) | Vaults and fixed-term lending | 12+ |

Sizes assume an engineer who knows FRAME, and exclude audit lead time. With two or three engineers
working in parallel where dependencies allow, phases 0–4 reach mainnet in roughly 9–12 months,
audits included. Treat these numbers as planning ranges, not commitments.

D1–D3 were decided on 2026-12-10 (section 8): native pallets, bridged assets stay in `Assets` with a
registry, and token policy through a vendored `pallet-assets` with a transfer hook.

## 2. Where XODE stands today

Measured on Polkadot mainnet at XODE block **5,742,560** (2026-12-07), with read-only storage queries
(appendix A).

| Area | Today |
|---|---|
| Native token | XON, 12 decimals, existential deposit 0.001 XON, total issuance about 1.265 billion XON. Transaction fees: 20% to the treasury, 80% to the block author (shared with delegators). Fees are payable in XON only |
| Issued assets | `Assets` (index 50) holds 8 assets. **Bridged from Asset Hub:** USDT `1984` (360.71 USDT, 33 holders), MPC `50000103`, DON `50000111`, DOT `100000000`. **Local:** GEM, gXON, HUG, XAV (ids 1,000,000,001–004). Any account can create an asset for a 100 XON deposit. `ForeignAssets` (index 101) exists but holds no assets |
| DEX | `AssetConversion` (index 100): constant-product AMM with a 0.3% LP fee. Every pool pairs with XON, so multi-hop swaps route through XON (up to 3 hops). New pools need 2 Technical Committee approvals (`AssetWaiting`). **One pool on mainnet: XON/USDT, holding 10 XON and 50 USDT** |
| Cross-chain | XCM with Asset Hub (inbound and outbound channels) and Hydration (outbound only). XCM execution can be paid in XON, DOT or USDT |
| Treasury | 1,000,047 XON. Multi-asset `spend` with `AssetRate` conversion. Never spent from |
| Governance | Technical Committee (3 members) and Treasury Council (3 members). No sudo; root actions go through `Whitelist`. Thresholds are "more than 2/3", which means unanimous with 3 members |
| Locks | `orml-vesting` (XON), `asset-vesting` (local assets), `account-freezer` (admin freeze and self-lock) |
| Contracts | `pallet-contracts` (21 contracts), `pallet-revive` with EVM support (0 contracts), ERC-20 precompiles for `Assets` and `PoolAssets` |
| Not present | Multisig, proxy, scheduler, identity or credentials, oracle, order book, escrow, checks, payment channels |

## 3. XRPL features and how XODE gets them

| XRPL feature | What it gives users | XODE today | Plan | Phase |
|---|---|---|---|---|
| Payments with destination and source tags, memos, invoice ID | Exchanges and custodians credit deposits to one shared account by tag | Plain transfers; tags only through `system.remark` | `pay` call with tags, invoice ID and memo; `RequireDestTag` account flag | 1 |
| Cross-currency payments (`SendMax`, `DeliverMin`, partial payments, `delivered_amount`) | Pay in one asset, the recipient receives another | AMM swaps accept a `send_to` account, but there is no payment record or `delivered_amount` | `pay_cross_currency` over the AMM; over the router from Phase 3 | 1, 3 |
| Escrow: time-based and crypto-condition (XRP; tokens since XLS-85) | Conditional or time-locked settlement; hash-locked swaps | Vesting only (admin-driven) | Escrow pallet: `finish_after`, `cancel_after`, SHA-256 hashlock; XON and assets | 1 |
| Checks | Pull payments and invoices; the receiver cashes them | None | Checks pallet | 1 |
| Fees in XRP, burned; owner reserve per ledger object | Spam resistance | Fees in XON only; storage deposits vary by pallet | Accept fees in USDT; one owner-deposit rule for every new financial object; burning is a tokenomics decision | 1 |
| Multi-signing (`SignerList`), regular key | Institutional custody, key rotation | None | `pallet_multisig` and `pallet_proxy` | 0 |
| Issued tokens: trust lines and Multi-Purpose Tokens (XLS-33) with flags such as RequireAuth, CanLock, CanClawback, CanTransfer, CanTrade, TransferFee, MaximumAmount | Regulated stablecoins and real-world assets, with protections holders can rely on | `pallet-assets` roles. The admin can always force-transfer; no transfer fee, supply cap or holder allow-list | Token policy: capability flags fixed at creation and enforced on every transfer path | 2 |
| Freeze: individual, global, NoFreeze, Deep Freeze (XLS-77) | Compliance | `pallet-assets` freeze, thaw and block; `account-freezer` for XON | Policy flags, including deep freeze and renouncing the freeze power | 2 |
| Clawback (XLS-39), opt-in at creation | Issuer recovery that holders know about in advance | Admin `force_transfer`, always available | Opt-in clawback flag | 2 |
| Credentials (XLS-70), DepositPreauth, Permissioned Domains (XLS-80) | KYC attestations without personal data on chain | None | Credentials pallet; deposit authorization | 2 |
| Order book (`OfferCreate`, `OfferCancel`; IOC, FOK, passive, sell; expiry; auto-bridging through XRP) | Limit orders and market making | AMM only | Order-book pallet that auto-bridges through XON | 3 |
| AMM (XLS-30), with LP fee voting and an auction slot | Passive liquidity | `AssetConversion`, one global 0.3% fee | Keep it. Per-pool fee voting is deferred (it would mean replacing or vendoring the AMM) | – |
| Payment engine: best execution across AMM and order books | Best price for payments and swaps | None | Router pallet and a quote runtime API | 3 |
| Permissioned DEX (XLS-81) | Regulated trading venues | None | Order books open only to holders of accepted credentials | 3 |
| Payment channels | Off-chain micropayments, settled later | None | Payment-channel pallet | 4 |
| Price oracles (XLS-47) | On-chain reference prices | `AssetRate`, set by governance for the treasury only | Oracle pallet, or vendored `orml-oracle` | 4 |
| Cross-chain bridge (XLS-38) | Interoperability | XCM; USDT vault from Ethereum and BSC (separate project) | XCM `AssetExchanger` over the router, so other chains can swap through XODE | 4 |
| Batch (XLS-56) | Several operations in one atomic transaction | `Utility.batch_all` | Already available | – |
| Single Asset Vault (XLS-65), Lending (XLS-66) | Pooled credit | None | Optional Phase 5 | 5 |
| NFTs (XLS-20), DID (XLS-40) | – | – | Out of scope for this roadmap | – |

We deliberately do **not** copy:

- XRPL consensus and validator lists: Polkadot provides XODE's security.
- Trust-line rippling: XRPL itself moved on to Multi-Purpose Tokens.
- Tickets: Substrate nonces plus multisig cover the use case.
- Amendment voting: we ship features as runtime upgrades through governance.

## 4. Target architecture

```
 Users: wallets (Xterium, Nova, Talisman), exchanges, issuers, EVM dApps (precompiles), other chains (XCM)
 ────────────────────────────────────────────────────────────────────────────────────────────────────────
 Runtime APIs   quote · order-book depth · account objects · oracle price
 ────────────────────────────────────────────────────────────────────────────────────────────────────────
 Payments       pay (tags, memo, invoice) · pay_cross_currency · checks · escrow · payment channels
 Markets        router ──┬── AMM (AssetConversion, XON-paired pools)
                         └── order book (limit orders, XON auto-bridging, permissioned books)
 Compliance     token policy flags · credentials · deposit authorization · freezes
 Data           price oracle
 ────────────────────────────────────────────────────────────────────────────────────────────────────────
 Ledger         Balances (XON) · Assets (+ policy hook) · ForeignAssets · PoolAssets (LP tokens)
 Custody        multisig · proxy · account flags (RequireDestTag, DepositAuth)
 Foundations    bridged-asset registry · treasury · governance · TxPause
```

Rules every new financial pallet follows:

- **One asset identifier.** Assets are `xcm::v5::Location`, the same `AssetKind` the AMM uses, after
  Phase 0 makes `Location::here()` mean XON. Pallets go through the existing `fungible`/`fungibles`
  unions, so XON, local assets and foreign assets behave the same.
- **Owner deposit for every object.** Orders, escrows, checks, channels, credentials and oracle feeds
  each hold a deposit from their owner, returned when the object is removed (XRPL's owner reserve).
- **Locked funds stay with the owner where possible**, as a hold rather than a transfer into one
  shared pallet account (decision D7).
- **Bounded, benchmarked work.** Every loop has a limit. Order matching processes at most `max_fills`
  per extrinsic and refunds unused weight.
- **Invariants in `try_state`**, for example "the sum of open escrows equals the funds held for them".
- **Complete events**, including `delivered_amount`, so indexers and exchanges never infer amounts.
- **Runtime APIs for reads.** polkadot-api calls runtime APIs directly, so no custom node RPC is needed.
- **Launch paused.** New calls go live paused through `TxPause` and are unpaused after a soak period,
  the same way the genesis config pauses swaps.

## 5. Phases

### Phase 0: Hardening (6–8 engineer-weeks)

Evidence, fixes and migrations are in [`XIP-Runtime-Hardening.md`](XIP-Runtime-Hardening.md).

1. **Bridged-asset registry.** XCM should mint only assets on an explicit list. Set `NextAssetId`.
   USDT 1984's roles stay with their current holder (decision of 2026-12-07).
2. **Treasury clock.** The treasury reads its block number from `()`, which always returns 0, so
   spend periods never elapse and spends never expire. Fix it before the first spend (none have been
   made yet).
3. **XON's key in the DEX.** The DEX uses `Location::parent()` for XON, but in XCM that location
   means DOT (the setting was copied from Asset Hub, where DOT is the native token). Switch to
   `Location::here()` and migrate the single pool while it is the only one.
4. **XCM.** Limit free (unpaid) execution to the relay chain; send XCM fees to the treasury instead of
   a hardcoded personal account; replace test weights with benchmarked ones.
5. **Custody.** Add `pallet_multisig` and `pallet_proxy` for treasury operations and future issuers.
6. **Production safety.** Turn off unstable contract host functions; remove the `RootTesting` pallet.
7. **Engineering baseline.** Fix the staking test mock, re-enable tests and clippy in CI, repair the
   `runtime-benchmarks` build, benchmark the placeholder weights, and add an XCM end-to-end test with
   Asset Hub.
8. **Fee sharing.** Fix the order-dependent delegator payout in `ToAuthor`.
9. **Governance thresholds.** With 3 members every action is unanimous (decision D6).

Exit: `spec_version` 17 live on mainnet, CI runs tests, and an XCM USDT round trip with Asset Hub
passes in CI.

### Phase 1: Payments (8–12 engineer-weeks)

1. **Payments pallet** (`XIP-Payments`)
   - `pay(dest, asset, amount, dest_tag, source_tag, invoice_id, memo)`: one event with every field
     an exchange needs to credit a deposit.
   - `pay_cross_currency(dest, send_asset, send_max, deliver_asset, deliver_amount, deliver_min, path)`:
     swaps through the AMM and delivers to `dest`. A partial payment is allowed only when `deliver_min`
     is set, and the event reports `delivered_amount`. On XRPL, exchanges that read the requested
     amount instead of the delivered amount have been exploited through partial payments.
   - Account flag `RequireDestTag`: the call filter also rejects plain `transfer*` calls to that
     account, so untagged exchange deposits fail instead of getting lost.
   - Runtime API `quote_payment`.
2. **Escrow pallet** (`XIP-Escrow`): `create`, `finish` and `cancel`, with `finish_after`, `cancel_after`
   and an optional SHA-256 hashlock (which also enables hash-locked cross-chain swaps). Works for XON
   and assets.
3. **Checks pallet** (`XIP-Checks`): `create`, `cash` and `cancel`, with an expiry. Funds are not
   locked; cashing fails if the sender can't cover it, as on XRPL.
4. **Fees in USDT** (`XIP-Fees-In-Assets`): add `ChargeAssetTxPayment` from
   `pallet-asset-conversion-tx-payment`. The dependency and a weights file are already in the repo,
   but nothing is configured. This changes the transaction extension, so we must:
   - bump `transaction_version`;
   - update `EthExtraImpl`;
   - coordinate with the wallets and with the USDT vault, which signs extrinsics and checks the list
     of transaction extensions when it starts.

   It depends on Phase 0 item 3 and on deeper XON/USDT liquidity.

Exit: one end-to-end test that brings USDT in from Asset Hub, makes a tagged payment to an exchange
account, creates and finishes a hash-locked escrow, cashes a check, and pays cross-currency from USDT
to XON. Also benchmarks and an audit; launched paused, then unpaused.

### Phase 2: Issued tokens and compliance (8–12 engineer-weeks)

1. **Token policy** (`XIP-Token-Policy`), modeled on XRPL Multi-Purpose Tokens.
   - Capability flags are set when the token is created: `can_freeze`, `can_clawback`,
     `require_auth`, `can_transfer`, `can_trade`, `can_escrow`, `transfer_fee` (basis points, paid to
     the issuer), `max_supply` and a metadata URI. An issuer can later give a capability up but never
     add one. This is the holder protection XRPL issuers rely on.
   - Calls: create the token, authorize or unauthorize holders, freeze, deep freeze, global freeze,
     clawback (only if flagged), set metadata, renounce a capability.
   - The policy must hold on **every** path that moves tokens: extrinsics, DEX swaps, XCM, the EVM
     ERC-20 precompile, vesting and escrow. `pallet-assets` 48.1.0 has no transfer hook (only a
     sender-side `FrozenBalance`), which is why decision D3 is needed.
   - Existing assets keep their current behaviour.
2. **Credentials pallet** (`XIP-Credentials`), modeled on XLS-70. An issuer creates a credential for a
   subject (type, expiry, URI hash), the subject accepts it, and either side can delete it. No
   personal data goes on chain. Tokens with `require_auth` can authorize any holder that has an
   accepted credential of the right type.
3. **Deposit authorization**: an account flag plus a list of preauthorized accounts or credential
   types. It is enforced on payments, escrow and checks, and on plain transfers through the call
   filter.

Exit: a test token that requires KYC, can be frozen and clawed back, and charges a 0.1% transfer fee
behaves correctly through transfers, the DEX, escrow and the ERC-20 precompile.

### Phase 3: Markets (12–18 engineer-weeks)

1. **Order-book pallet** (`XIP-Orderbook`)
   - Limit orders with price-time priority. Flags: IOC, FOK, post-only (XRPL "passive") and sell.
     Orders can expire and be cancelled.
   - Matching runs inside the extrinsic that places the order and stops after `max_fills` matches.
   - Pairs that don't include XON are auto-bridged through XON when that gives a better price, like
     XRPL auto-bridging and like our XON-paired AMM.
   - Each resting order holds an owner deposit. Each pair has a tick size and a lot size. Self-trades
     are prevented.
   - Pair listing follows decision D4.
   - Runtime APIs for order-book depth and for an account's open orders.
   - Property tests (funds are conserved; the book is never crossed after matching), fuzzing, and
     worst-case benchmarks.
2. **Router** (`XIP-Router`): best execution across the AMM and the order book, for swaps and for
   `pay_cross_currency`. This is the equivalent of XRPL's payment engine. The `quote` API returns the
   chosen path.
3. **Permissioned order books** (like XLS-81): books open only to holders of accepted credentials.

Exit: a market maker can quote on the order book, and a cross-currency payment takes whichever of the
AMM and the order book gives the better price. Audit.

### Phase 4: Channels, oracles, interop (8–12 engineer-weeks)

1. **Payment channels** (`XIP-Payment-Channels`): open, fund, claim and close. The sender signs
   cumulative claims off chain; closing waits out a settle delay. This fits micropayments in games.
2. **Price oracle** (`XIP-Oracle`): each provider owns its feed, and feeds are aggregated by median.
   Either write an XLS-47-style pallet or vendor `orml-oracle` the same way `orml-vesting` is
   vendored. The oracle can also keep `AssetRate` current for the treasury.
3. **XCM swaps** (`XIP-XCM-Exchange`): set `XcmConfig::AssetExchanger` (currently `()`) to an adapter
   over the router. Other chains can then swap through XODE liquidity in one XCM program, which is
   the basis for payment corridors.
4. **EVM precompiles** for payments, escrow and the order book, so Solidity apps on `pallet-revive`
   can use them.

Exit: a corridor demo in which USDT from Asset Hub is swapped on XODE and delivered in another asset
within one XCM program.

### Phase 5: Credit (optional, 12+ engineer-weeks)

Vaults and fixed-term lending, modeled on XLS-65 and XLS-66. Do this only with a concrete lending
partner, a live oracle, and a separate audit.

### Work that runs through every phase

- **Wallets** (Xterium, Nova, Talisman, PolkadotJS): new calls, destination tags, choice of fee asset.
- **Indexer and explorer** (Subsquid, node.xode.net): the new events.
- **Developer access**: polkadot-api descriptors and integration examples.
- **Liquidity.** The only pool holds 10 XON and 50 USDT. Cross-currency payments and USDT fees need
  real depth from market makers or treasury-seeded liquidity, which is a governance decision.
- **Settlement-asset supply.** The USDT vault (`xode-vault`) is the bridge from Ethereum and BSC.
  It pays out USDT 1984 from a float that is topped up over XCM from Asset Hub, and it never mints.
  So 1984 is backed by Asset Hub alone; on 2026-12-07 that backing was 360.967 USDT for a supply of
  360.71. The vault also has to change with this roadmap:
  - it accepts only spec versions on its allow-list, so add each upgrade before enactment;
  - its I4 config names the current 1984 role holder (`XqEQ7FCB…`; updated in the vault on 2026-12-10);
  - Phase 1 changes the transaction extensions the vault signs with.

  1984's roles stay with the account that holds them today, so its backing relies on that key
  never minting 1984. Only XCM from Asset Hub creates it.

## 6. Definition of done for a financial pallet

- [ ] An approved XIP covering calls, storage, events, errors, invariants, threat model and migration.
- [ ] Unit tests on a mock runtime, property tests for the invariants, and `try_state` checks.
- [ ] Benchmarked weights (no `()` or placeholders); bounded storage and loops.
- [ ] An owner deposit for every object a user can create.
- [ ] A runtime API for every read wallets need; events complete enough for indexers.
- [ ] try-runtime against a mainnet snapshot; idempotent migrations with pre- and post-upgrade checks.
- [ ] An end-to-end test in CI on zombienet (para 3417 with Asset Hub) or chopsticks.
- [ ] An external audit before mainnet.
- [ ] Canary or testnet first (the Kusama deployment, para 3344, if it is still live; otherwise Paseo).
- [ ] On mainnet, calls start paused through `TxPause` and are unpaused after a soak period. Release
      notes follow the `RELEASE_NOTES.md` format, and `spec_version` is bumped.

## 7. XIPs to write

| XIP | Phase | Covers |
|---|---|---|
| `XIP-Runtime-Hardening` | 0 | Written; see the companion file |
| `XIP-Runtime-Multisig-Proxy` | 0 | Both pallets, deposits, proxy types (Any, NonTransfer, Governance, Assets; later Payments and Trading) |
| `XIP-Payments` | 1 | `pay`, `pay_cross_currency`, account flags, quote API |
| `XIP-Escrow` | 1 | Time and hashlock escrow for XON and assets |
| `XIP-Checks` | 1 | Checks |
| `XIP-Fees-In-Assets` | 1 | `ChargeAssetTxPayment`, transaction-version change, wallet rollout |
| `XIP-Token-Policy` | 2 | Capability flags, enforcement hook, holder protections |
| `XIP-Credentials` | 2 | Credentials, deposit authorization |
| `XIP-Orderbook` | 3 | Order book, matching, auto-bridging, listing |
| `XIP-Router` | 3 | Best execution across AMM and order book |
| `XIP-Payment-Channels` | 4 | Payment channels |
| `XIP-Oracle` | 4 | Price feeds and aggregation |
| `XIP-XCM-Exchange` | 4 | `AssetExchanger`, corridors |

## 8. Decisions needed

| # | Decision | Options | Recommendation |
|---|---|---|---|
| D1 | How to build the primitives | Native pallets, or ink!/Solidity contracts | **Decided 2026-12-10: native pallets.** Fees in assets, holder protections, XCM swaps and best-execution routing need runtime hooks that contracts can't reach. Contracts stay for application logic |
| D2 | Where bridged assets live | (a) Stay in `Assets`, with an explicit registry; (b) move to `ForeignAssets`, keyed by full `Location` | **Decided 2026-12-10: (a).** Asset ids and roles stay the same for wallets, the vault and the pool; USDT 1984's roles stay with their current holder (decided 2026-12-07). Rule: one asset id, one reserve; a bridge that mints gets its own asset id. Revisit (b) when we bridge from more chains |
| D3 | How token policy is enforced | (a) Vendor `pallet-assets` and add a transfer hook; (b) a new ledger pallet in the style of XRPL Multi-Purpose Tokens; (c) a wrapper pallet only | **Decided 2026-12-10: (a).** One ledger, and every path (DEX, XCM, precompile, vesting, escrow) passes through the hook. The diff is small and we maintain it the same way as `orml-vesting`. (c) can't cover DEX or XCM transfers; (b) doubles what has to be audited |
| D4 | How order-book pairs are listed | Governance approval per pair (like `AssetWaiting`), or permissionless with a deposit | **Governance approval at launch**; revisit after a year |
| D5 | Fee policy | Keep the 20% treasury / 80% author split; burn part of the fees (XRPL burns all of them); accept USDT | **Keep the split and accept USDT** (Phase 1). Burning is a tokenomics decision for the Foundation |
| D6 | Governance for financial operations | Grow the Technical Committee and Treasury Council beyond 3; add an emergency origin limited to pausing and freezing | **Both.** With 3 members every action is unanimous, so one unreachable member blocks an emergency pause |
| D7 | Where locked funds live | Holds in the owner's account (`MutateHold` for XON; `pallet-assets-holder` for assets), or one pallet account | **Holds.** A bookkeeping bug can't hand one user's funds to another, and balances stay visible on the owner's account |
| D8 | Time base for escrow, checks and channels | `pallet_timestamp` (milliseconds), or relay-chain block numbers (as vesting uses) | **Timestamps.** These contracts are written in dates, as on XRPL |
| D9 | Canary network | Kusama deployment (para 3344), or a Paseo testnet | **Kusama**, if that deployment is still live |

## 9. Next steps

1. ~~Settle D1–D3.~~ Decided on 2026-12-10.
2. Implement `XIP-Runtime-Hardening` and ship it as `spec_version` 17. In progress: H1 is implemented on
   branch `xrp-financial` (2026-12-10).
3. Meanwhile, write `XIP-Payments` and `XIP-Escrow`, and agree with the Foundation on liquidity for
   the XON/USDT pool.

## Appendix A: how the figures were measured

Read-only storage reads and runtime-API calls with `polkadot-api` 3.3.0 against
`wss://polkadot-rpcnode.xode.net` (XODE) and `wss://polkadot-asset-hub-rpc.polkadot.io` (Asset Hub),
on 2026-12-07, at XODE finalized block 5,742,560 (`spec_version` 16). No transactions were sent.

| Item | Value |
|---|---|
| `Balances.TotalIssuance` | 1,264,937,439.99 XON |
| `Assets.NextAssetId` | not set |
| `Assets` | 8 assets (ids listed in section 2) |
| `ForeignAssets` | 0 assets |
| `AssetConversion.Pools` | 1: XON/USDT, reserves 10 XON / 50 USDT |
| `AssetWaiting.PoolDetailsById` | empty (the pool predates `AssetWaiting`) |
| `TxPause.PausedCalls` | empty |
| Treasury (`py/trsry`) | 1,000,047.33 XON; `SpendCount` 0; `LastSpendPeriod` 0; no approvals |
| Technical Committee, Treasury Council, VestingAdmins | 3, 3 and 0 members |
| HRMP channels | inbound from 1000; outbound to 1000 and 2034 |
| `Contracts` / `Revive` | 21 contracts (7 code blobs) / 0 |
| Asset Hub ids 1984, 50000103, 50000111 | USDt, MPC, DON (same ids as on XODE) |

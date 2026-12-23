# Managed Delegatee

**Status:** Proposed

A fixed or recurring delegation names one delegatee key that signs every pull
and picks any receiver. A leaked key drains subscribers up to their caps, and
replacing it needs every subscriber to re-approve, since the delegatee is a
delegation seed.

A `ManagedDelegatee` splits that key: an `owner` (admin, e.g. a manually
approved MPC key) sets which `puller` (automated operator) may pull and which
`destination` receives funds. A delegation binds to it by setting `delegatee` to
its PDA, as a subscription binds to its Plan.

## Address

`["managed_delegatee", owner, id]`, `id` a little-endian `u32` chosen by the
owner so one owner can hold several. Only the owner can create at its address.

## Layout

| Offset | Size | Field                                    |
| ------ | ---- | ---------------------------------------- |
| 0      | 1    | discriminator (`6`)                      |
| 1      | 1    | version                                  |
| 2      | 1    | bump                                     |
| 3      | 32   | owner                                    |
| 35     | 4    | id                                       |
| 39     | 32   | puller (zero = owner only)               |
| 71     | 32   | destination (receiver owner, zero = any) |

103 bytes.

## Instructions

| Disc | Name                     | Signer          | Purpose                                   |
| ---- | ------------------------ | --------------- | ----------------------------------------- |
| 19   | `CreateManagedDelegatee` | owner           | Create with `id`, `puller`, `destination` |
| 20   | `UpdateManagedDelegatee` | owner           | Replace `puller` and `destination`        |
| 21   | `TransferManaged`        | puller or owner | Pull a bound fixed/recurring delegation   |

`UpdateManagedDelegatee` takes `expected_puller` and `expected_destination` and
fails on mismatch, so a stale approval cannot revert a newer change. It emits
`ManagedDelegateeUpdated` (event `7`). Any value is allowed, including zero.

`TransferManaged` takes the `TransferFixed`/`TransferRecurring` accounts and
`TransferData`, with `delegatee` replaced by `managed_delegatee` then a `caller`
signer. It dispatches on the delegation's discriminator and, before the existing
limits, requires:

1. `header.delegatee == managed_delegatee`.
2. `managed_delegatee` owned by this program, discriminator `6`.
3. `caller` is `puller` or `owner`.
4. `destination` is zero or the owner of `receiver_ata`.

`TransferFixed`/`TransferRecurring` cannot pull a bound delegation: they
require the delegatee to sign, and no transaction can sign for a PDA. Transfer
events log the PDA as `delegatee`; on hooked mints `caller` is the
`TransferContext` initiator (ADR-005).

## Rotation

One `UpdateManagedDelegatee` rebinds every delegation to a new treasury or
operator. Pulls by the old puller fail once it lands. No subscriber action.

The owner is fixed for the account's lifetime. Use a multisig (e.g. Squads) as
owner so its keys rotate without changing the address; losing the owner means
every subscriber re-approves against a new managed delegatee.

## Compatibility

No change to delegation layouts, create, transfer or revoke instructions, Plans
or subscriptions. Wallet-delegatee delegations stay unrestricted. Moving a
subscriber over takes one new delegation (and revoking the old); rotations after
that take none.

## Trust

The subscriber trusts the owner to pick puller and destination; amount, period
and expiry stay fixed on the delegation. Stealing needs the owner key, or the
puller key while `destination` is zero. With a destination set, a leaked puller
can only overcharge into the owner's treasury, up to the cap.

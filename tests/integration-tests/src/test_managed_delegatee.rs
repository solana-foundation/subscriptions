use crate::{
    event_engine::event_authority_pda,
    instructions::{
        create_managed_delegatee::{self, CreateManagedDelegateeData},
        transfer_managed,
        update_managed_delegatee::{self, UpdateManagedDelegateeData},
    },
    state::{FixedDelegation, ManagedDelegatee, RecurringDelegation},
    tests::{
        asserts::TransactionResultExt,
        constants::{MINT_DECIMALS, PROGRAM_ID, SYSTEM_PROGRAM_ID, TOKEN_PROGRAM_ID},
        pda::get_subscription_authority_pda,
        utils::{
            build_and_send_transaction, current_ts, days, get_ata_balance, init_ata, init_mint,
            initialize_subscription_authority_action, setup, CreateDelegation, TransferDelegation,
        },
    },
    SubscriptionsError,
};
use litesvm::{types::TransactionResult, LiteSVM};
use solana_clock::Clock;
use solana_instruction::{AccountMeta, Instruction};
use solana_instruction_error::InstructionError;
use solana_keypair::Keypair;
use solana_pubkey::Pubkey;
use solana_signer::Signer;
use spl_associated_token_account_interface::address::get_associated_token_address_with_program_id;

const ID: u32 = 7;

fn addr(pubkey: &Pubkey) -> pinocchio::Address {
    pubkey.to_bytes().into()
}

fn managed_pda(owner: &Pubkey, id: u32) -> Pubkey {
    Pubkey::find_program_address(&[ManagedDelegatee::SEED, owner.as_ref(), &id.to_le_bytes()], &PROGRAM_ID).0
}

fn event_authority() -> Pubkey {
    Pubkey::new_from_array(event_authority_pda::ID.to_bytes())
}

fn as_bytes<T>(value: &T) -> &[u8] {
    unsafe { std::slice::from_raw_parts(value as *const T as *const u8, core::mem::size_of::<T>()) }
}

#[allow(clippy::result_large_err)]
fn create_at(
    litesvm: &mut LiteSVM,
    owner: &Keypair,
    pda: Pubkey,
    id: u32,
    puller: Pubkey,
    destination: Pubkey,
) -> TransactionResult {
    let data = CreateManagedDelegateeData { id, puller: addr(&puller), destination: addr(&destination) };
    let ix = Instruction {
        program_id: PROGRAM_ID,
        accounts: vec![
            AccountMeta::new(owner.pubkey(), true),
            AccountMeta::new(pda, false),
            AccountMeta::new_readonly(SYSTEM_PROGRAM_ID, false),
        ],
        data: [&[*create_managed_delegatee::DISCRIMINATOR][..], as_bytes(&data)].concat(),
    };
    build_and_send_transaction(litesvm, &[owner], &owner.pubkey(), &ix)
}

#[allow(clippy::result_large_err)]
pub(crate) fn create(
    litesvm: &mut LiteSVM,
    owner: &Keypair,
    puller: Pubkey,
    destination: Pubkey,
) -> (TransactionResult, Pubkey) {
    let pda = managed_pda(&owner.pubkey(), ID);
    (create_at(litesvm, owner, pda, ID, puller, destination), pda)
}

#[allow(clippy::result_large_err)]
fn update(
    litesvm: &mut LiteSVM,
    signer: &Keypair,
    pda: Pubkey,
    puller: Pubkey,
    destination: Pubkey,
    expected: (Pubkey, Pubkey),
) -> TransactionResult {
    let data = UpdateManagedDelegateeData {
        puller: addr(&puller),
        destination: addr(&destination),
        expected_puller: addr(&expected.0),
        expected_destination: addr(&expected.1),
    };
    let ix = Instruction {
        program_id: PROGRAM_ID,
        accounts: vec![
            AccountMeta::new_readonly(signer.pubkey(), true),
            AccountMeta::new(pda, false),
            AccountMeta::new_readonly(event_authority(), false),
            AccountMeta::new_readonly(PROGRAM_ID, false),
        ],
        data: [&[*update_managed_delegatee::DISCRIMINATOR][..], as_bytes(&data)].concat(),
    };
    build_and_send_transaction(litesvm, &[signer], &signer.pubkey(), &ix)
}

pub(crate) struct Pull {
    pub delegation: Pubkey,
    pub delegator: Pubkey,
    pub mint: Pubkey,
    pub managed: Pubkey,
}

#[allow(clippy::result_large_err)]
fn pull(litesvm: &mut LiteSVM, p: &Pull, caller: &Keypair, receiver_ata: Pubkey, amount: u64) -> TransactionResult {
    pull_with(litesvm, p, caller, receiver_ata, amount, vec![])
}

#[allow(clippy::result_large_err)]
pub(crate) fn pull_with(
    litesvm: &mut LiteSVM,
    p: &Pull,
    caller: &Keypair,
    receiver_ata: Pubkey,
    amount: u64,
    remaining: Vec<AccountMeta>,
) -> TransactionResult {
    let token_program = litesvm.get_account(&p.mint).unwrap().owner;
    let (subscription_authority, _) = get_subscription_authority_pda(&p.delegator, &p.mint);
    let delegator_ata = get_associated_token_address_with_program_id(&p.delegator, &p.mint, &token_program);
    let ix = Instruction {
        program_id: PROGRAM_ID,
        accounts: vec![
            AccountMeta::new(p.delegation, false),
            AccountMeta::new_readonly(subscription_authority, false),
            AccountMeta::new(delegator_ata, false),
            AccountMeta::new(receiver_ata, false),
            AccountMeta::new_readonly(p.mint, false),
            AccountMeta::new_readonly(token_program, false),
            AccountMeta::new_readonly(p.managed, false),
            AccountMeta::new_readonly(caller.pubkey(), true),
            AccountMeta::new_readonly(event_authority(), false),
            AccountMeta::new_readonly(PROGRAM_ID, false),
        ]
        .into_iter()
        .chain(remaining)
        .collect(),
        data: [
            vec![*transfer_managed::DISCRIMINATOR],
            amount.to_le_bytes().to_vec(),
            p.delegator.to_bytes().to_vec(),
            p.mint.to_bytes().to_vec(),
        ]
        .concat(),
    };
    build_and_send_transaction(litesvm, &[caller], &caller.pubkey(), &ix)
}

struct Env {
    litesvm: LiteSVM,
    alice: Keypair,
    owner: Keypair,
    puller: Keypair,
    treasury: Pubkey,
    treasury_ata: Pubkey,
    puller_ata: Pubkey,
    mint: Pubkey,
    managed: Pubkey,
}

fn wallet(litesvm: &mut LiteSVM) -> Keypair {
    let k = Keypair::new();
    litesvm.airdrop(&k.pubkey(), 1_000_000_000).unwrap();
    k
}

fn env(destination_is_treasury: bool) -> Env {
    let (mut litesvm, alice) = setup();
    let owner = wallet(&mut litesvm);
    let puller = wallet(&mut litesvm);
    let treasury = Pubkey::new_unique();

    let mint = init_mint(&mut litesvm, TOKEN_PROGRAM_ID, MINT_DECIMALS, 1_000_000_000, Some(alice.pubkey()), &[]);
    init_ata(&mut litesvm, mint, alice.pubkey(), 100_000_000);
    let treasury_ata = init_ata(&mut litesvm, mint, treasury, 0);
    let puller_ata = init_ata(&mut litesvm, mint, puller.pubkey(), 0);
    initialize_subscription_authority_action(&mut litesvm, &alice, mint).0.assert_ok();

    let destination = if destination_is_treasury { treasury } else { Pubkey::default() };
    let (res, managed) = create(&mut litesvm, &owner, puller.pubkey(), destination);
    res.assert_ok();

    Env { litesvm, alice, owner, puller, treasury, treasury_ata, puller_ata, mint, managed }
}

fn fixed_pull(e: &mut Env, amount: u64) -> Pull {
    let expiry = current_ts() + days(1) as i64;
    let (res, delegation) = CreateDelegation::new(&mut e.litesvm, &e.alice, e.mint, e.managed).fixed(amount, expiry);
    res.assert_ok();
    Pull { delegation, delegator: e.alice.pubkey(), mint: e.mint, managed: e.managed }
}

#[test]
fn create_writes_layout() {
    let e = env(true);
    let account = e.litesvm.get_account(&e.managed).unwrap();
    assert_eq!(account.owner, PROGRAM_ID);

    let managed = ManagedDelegatee::load(&account.data).unwrap();
    let (owner, id, puller, destination) = (managed.owner, managed.id, managed.puller, managed.destination);
    assert_eq!(owner, addr(&e.owner.pubkey()));
    assert_eq!(id, ID);
    assert_eq!(puller, addr(&e.puller.pubkey()));
    assert_eq!(destination, addr(&e.treasury));
}

#[test]
fn create_twice_fails() {
    let mut e = env(true);
    create(&mut e.litesvm, &e.owner, Pubkey::default(), Pubkey::default())
        .0
        .assert_err(SubscriptionsError::ManagedDelegateeAlreadyExists);
}

#[test]
fn create_rejects_pda_of_other_id() {
    let (mut litesvm, _) = setup();
    let owner = wallet(&mut litesvm);
    let wrong = managed_pda(&owner.pubkey(), ID + 1);
    create_at(&mut litesvm, &owner, wrong, ID, Pubkey::default(), Pubkey::default())
        .assert_err(SubscriptionsError::InvalidManagedDelegateePda);
}

#[test]
fn puller_pulls_fixed_into_destination() {
    let mut e = env(true);
    let p = fixed_pull(&mut e, 50);

    pull(&mut e.litesvm, &p, &e.puller, e.treasury_ata, 30).assert_ok();

    assert_eq!(get_ata_balance(&e.litesvm, &e.treasury_ata), 30);
    let account = e.litesvm.get_account(&p.delegation).unwrap();
    assert_eq!({ FixedDelegation::load(&account.data).unwrap().amount }, 20);
}

#[test]
fn leaked_puller_cannot_redirect_funds() {
    let mut e = env(true);
    let p = fixed_pull(&mut e, 50);

    pull(&mut e.litesvm, &p, &e.puller, e.puller_ata, 30).assert_err(SubscriptionsError::UnauthorizedDestination);
    assert_eq!(get_ata_balance(&e.litesvm, &e.puller_ata), 0);
}

#[test]
fn fixed_cap_still_applies() {
    let mut e = env(true);
    let p = fixed_pull(&mut e, 50);

    pull(&mut e.litesvm, &p, &e.puller, e.treasury_ata, 51).assert_err(SubscriptionsError::AmountExceedsLimit);
}

#[test]
fn zero_destination_allows_any_receiver() {
    let mut e = env(false);
    let p = fixed_pull(&mut e, 50);

    pull(&mut e.litesvm, &p, &e.puller, e.puller_ata, 30).assert_ok();
    assert_eq!(get_ata_balance(&e.litesvm, &e.puller_ata), 30);
}

#[test]
fn owner_can_pull() {
    let mut e = env(true);
    let p = fixed_pull(&mut e, 50);

    pull(&mut e.litesvm, &p, &e.owner, e.treasury_ata, 10).assert_ok();
}

#[test]
fn stranger_cannot_pull() {
    let mut e = env(true);
    let p = fixed_pull(&mut e, 50);
    let stranger = wallet(&mut e.litesvm);

    pull(&mut e.litesvm, &p, &stranger, e.treasury_ata, 10).assert_err(SubscriptionsError::Unauthorized);
}

#[test]
fn recurring_pull_respects_period_limit() {
    let mut e = env(true);
    let now = e.litesvm.get_sysvar::<Clock>().unix_timestamp;
    let (res, delegation) = CreateDelegation::new(&mut e.litesvm, &e.alice, e.mint, e.managed).recurring(
        40,
        days(1),
        now,
        now + days(30) as i64,
    );
    res.assert_ok();
    let p = Pull { delegation, delegator: e.alice.pubkey(), mint: e.mint, managed: e.managed };

    pull(&mut e.litesvm, &p, &e.puller, e.treasury_ata, 40).assert_ok();
    pull(&mut e.litesvm, &p, &e.puller, e.treasury_ata, 1).assert_err(SubscriptionsError::AmountExceedsPeriodLimit);

    let account = e.litesvm.get_account(&p.delegation).unwrap();
    assert_eq!({ RecurringDelegation::load(&account.data).unwrap().amount_pulled_in_period }, 40);
}

#[test]
fn delegation_bound_to_other_delegatee_is_rejected() {
    let mut e = env(true);
    let (res, delegation) = CreateDelegation::new(&mut e.litesvm, &e.alice, e.mint, e.puller.pubkey())
        .fixed(50, current_ts() + days(1) as i64);
    res.assert_ok();
    let p = Pull { delegation, delegator: e.alice.pubkey(), mint: e.mint, managed: e.managed };

    pull(&mut e.litesvm, &p, &e.puller, e.treasury_ata, 10).assert_err(SubscriptionsError::Unauthorized);
}

#[test]
fn non_program_account_as_managed_delegatee_is_rejected() {
    let mut e = env(true);
    let mut p = fixed_pull(&mut e, 50);
    p.managed = e.puller.pubkey();

    pull(&mut e.litesvm, &p, &e.puller, e.treasury_ata, 10)
        .assert_err_instruction(InstructionError::InvalidAccountOwner);
}

#[test]
fn other_program_account_as_managed_delegatee_is_rejected() {
    let mut e = env(true);
    let mut p = fixed_pull(&mut e, 50);
    p.managed = get_subscription_authority_pda(&e.alice.pubkey(), &e.mint).0;

    pull(&mut e.litesvm, &p, &e.owner, e.treasury_ata, 10).assert_err(SubscriptionsError::InvalidAccountDiscriminator);
}

#[test]
fn legacy_transfer_cannot_pull_bound_delegation() {
    let mut e = env(true);
    let p = fixed_pull(&mut e, 50);

    TransferDelegation::new(&mut e.litesvm, &e.puller, e.alice.pubkey(), e.mint, p.delegation)
        .amount(10)
        .to(e.treasury_ata)
        .fixed()
        .assert_err(SubscriptionsError::Unauthorized);
}

#[test]
fn rotation_rebinds_without_subscriber() {
    let mut e = env(true);
    let p = fixed_pull(&mut e, 50);
    let new_puller = wallet(&mut e.litesvm);
    let new_treasury = Pubkey::new_unique();
    let new_treasury_ata = init_ata(&mut e.litesvm, e.mint, new_treasury, 0);

    update(&mut e.litesvm, &e.owner, e.managed, new_puller.pubkey(), new_treasury, (e.puller.pubkey(), e.treasury))
        .assert_ok();

    pull(&mut e.litesvm, &p, &e.puller, e.treasury_ata, 10).assert_err(SubscriptionsError::Unauthorized);
    pull(&mut e.litesvm, &p, &new_puller, e.treasury_ata, 10).assert_err(SubscriptionsError::UnauthorizedDestination);
    pull(&mut e.litesvm, &p, &new_puller, new_treasury_ata, 10).assert_ok();
    assert_eq!(get_ata_balance(&e.litesvm, &new_treasury_ata), 10);
}

#[test]
fn update_can_clear_destination() {
    let mut e = env(true);
    update(&mut e.litesvm, &e.owner, e.managed, e.puller.pubkey(), Pubkey::default(), (e.puller.pubkey(), e.treasury))
        .assert_ok();

    let account = e.litesvm.get_account(&e.managed).unwrap();
    assert_eq!({ ManagedDelegatee::load(&account.data).unwrap().destination }, pinocchio::Address::default());
}

#[test]
fn update_rejects_non_owner() {
    let mut e = env(true);
    update(&mut e.litesvm, &e.puller, e.managed, e.puller.pubkey(), e.puller.pubkey(), (e.puller.pubkey(), e.treasury))
        .assert_err(SubscriptionsError::Unauthorized);
}

#[test]
fn update_rejects_stale_approval() {
    let mut e = env(true);
    let stale = (Pubkey::new_unique(), e.treasury);
    update(&mut e.litesvm, &e.owner, e.managed, e.puller.pubkey(), Pubkey::default(), stale)
        .assert_err(SubscriptionsError::StaleManagedDelegateeApproval);

    let stale = (e.puller.pubkey(), Pubkey::new_unique());
    update(&mut e.litesvm, &e.owner, e.managed, e.puller.pubkey(), Pubkey::default(), stale)
        .assert_err(SubscriptionsError::StaleManagedDelegateeApproval);
}

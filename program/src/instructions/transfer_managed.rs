use pinocchio::{error::ProgramError, AccountView, ProgramResult};

use crate::{
    check_and_update_version, get_token_account_owner,
    helpers::{DelegationTransferAccounts, TransferData},
    instructions::{transfer_fixed_delegation, transfer_recurring_delegation},
    state::{common::AccountDiscriminator, managed_delegatee::ManagedDelegatee},
    AccountCheck, ProgramAccount, SubscriptionsError, DISCRIMINATOR_OFFSET,
};

/// Instruction discriminator byte for `TransferManaged`.
pub const DISCRIMINATOR: &u8 = &21;

/// Executes a transfer against a fixed or recurring delegation whose delegatee
/// is a [`ManagedDelegatee`].
///
/// Requires `caller` to be the managed delegatee's puller or owner and the
/// receiver to be owned by its destination (unless zero), then runs the
/// `TransferFixed` or `TransferRecurring` logic with the managed delegatee PDA
/// as the delegatee.
pub fn process(accounts: &mut [AccountView], transfer_data: &TransferData) -> ProgramResult {
    let [delegation_pda, subscription_authority, delegator_ata, receiver_ata, token_mint, token_program, managed_delegatee, caller, event_authority, self_program, remaining @ ..] =
        accounts
    else {
        return Err(SubscriptionsError::NotEnoughAccountKeys.into());
    };

    ProgramAccount::check(managed_delegatee)?;
    check_and_update_version(&mut managed_delegatee.try_borrow_mut()?, AccountDiscriminator::ManagedDelegatee)?;

    let accounts_struct = DelegationTransferAccounts::new(
        delegation_pda,
        subscription_authority,
        delegator_ata,
        receiver_ata,
        token_mint,
        token_program,
        managed_delegatee,
        caller,
        event_authority,
        self_program,
        remaining,
    )?;

    {
        let data = accounts_struct.delegatee.try_borrow()?;
        let managed = ManagedDelegatee::load(&data)?;
        managed.can_pull(accounts_struct.initiator.address())?;
        let receiver_owner = get_token_account_owner(&accounts_struct.receiver_ata.try_borrow()?)?;
        managed.check_destination(&receiver_owner)?;
    }

    let kind = *accounts_struct
        .delegation_pda
        .try_borrow()?
        .get(DISCRIMINATOR_OFFSET)
        .ok_or(SubscriptionsError::InvalidAccountData)?;

    match AccountDiscriminator::try_from(kind)? {
        AccountDiscriminator::FixedDelegation => transfer_fixed_delegation::execute(accounts_struct, transfer_data),
        AccountDiscriminator::RecurringDelegation => {
            transfer_recurring_delegation::execute(accounts_struct, transfer_data)
        }
        _ => Err(ProgramError::from(SubscriptionsError::InvalidAccountDiscriminator)),
    }
}

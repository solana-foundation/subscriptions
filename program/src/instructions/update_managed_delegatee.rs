use codama::CodamaType;
use core::mem::{size_of, transmute};
use pinocchio::{error::ProgramError, AccountView, Address, ProgramResult};

use crate::{
    check_and_update_version,
    event_engine::{self, EventSerialize},
    events::ManagedDelegateeUpdatedEvent,
    state::{common::AccountDiscriminator, managed_delegatee::ManagedDelegatee},
    AccountCheck, ProgramAccount, SignerAccount, SubscriptionsError, WritableAccount,
};

/// Instruction data payload for updating a [`ManagedDelegatee`].
#[repr(C, packed)]
#[derive(Debug, Clone, CodamaType)]
pub struct UpdateManagedDelegateeData {
    /// New operator key. Zero means owner only.
    pub puller: Address,
    /// New receiving wallet. Zero means any.
    pub destination: Address,
    /// Observed puller; a stale update cannot revert a newer change.
    #[codama(display(skip = always))]
    pub expected_puller: Address,
    /// Observed destination.
    #[codama(display(skip = always))]
    pub expected_destination: Address,
}

impl UpdateManagedDelegateeData {
    /// Serialized size in bytes.
    pub const LEN: usize = size_of::<Self>();

    /// Zero-copy deserialize from raw instruction bytes.
    pub fn load(data: &[u8]) -> Result<&Self, ProgramError> {
        if data.len() != Self::LEN {
            return Err(SubscriptionsError::InvalidInstructionData.into());
        }
        Ok(unsafe { &*transmute::<*const u8, *const Self>(data.as_ptr()) })
    }
}

/// Validated accounts for the [`UpdateManagedDelegatee`](crate::SubscriptionsInstruction::UpdateManagedDelegatee) instruction.
pub struct UpdateManagedDelegateeAccounts<'a> {
    pub owner: &'a AccountView,
    pub managed_delegatee: &'a mut AccountView,
    pub event_authority: &'a AccountView,
    pub self_program: &'a AccountView,
}

impl<'a> TryFrom<&'a mut [AccountView]> for UpdateManagedDelegateeAccounts<'a> {
    type Error = ProgramError;

    fn try_from(accounts: &'a mut [AccountView]) -> Result<Self, Self::Error> {
        let [owner, managed_delegatee, event_authority, self_program] = accounts else {
            return Err(SubscriptionsError::NotEnoughAccountKeys.into());
        };

        SignerAccount::check(owner)?;
        WritableAccount::check(managed_delegatee)?;
        ProgramAccount::check(managed_delegatee)?;

        Ok(Self { owner, managed_delegatee, event_authority, self_program })
    }
}

/// Instruction discriminator byte for `UpdateManagedDelegatee`.
pub const DISCRIMINATOR: &u8 = &20;

/// Replaces the `puller` and `destination` of a [`ManagedDelegatee`].
///
/// Only the owner may call this. The `expected_*` fields must match the live
/// account, else the update is rejected as
/// [`StaleManagedDelegateeApproval`](SubscriptionsError::StaleManagedDelegateeApproval).
pub fn process(accounts: &mut [AccountView], data: &UpdateManagedDelegateeData) -> ProgramResult {
    let accounts = UpdateManagedDelegateeAccounts::try_from(accounts)?;

    {
        let mut account_data = accounts.managed_delegatee.try_borrow_mut()?;
        check_and_update_version(&mut account_data, AccountDiscriminator::ManagedDelegatee)?;
        let managed = ManagedDelegatee::load_mut(&mut account_data)?;

        if managed.owner != *accounts.owner.address() {
            return Err(SubscriptionsError::Unauthorized.into());
        }
        if managed.puller != data.expected_puller || managed.destination != data.expected_destination {
            return Err(SubscriptionsError::StaleManagedDelegateeApproval.into());
        }

        managed.puller = data.puller;
        managed.destination = data.destination;
    }

    let event = ManagedDelegateeUpdatedEvent::new(
        *accounts.managed_delegatee.address(),
        *accounts.owner.address(),
        data.puller,
        data.destination,
    );
    event_engine::emit_event(&crate::ID, accounts.event_authority, accounts.self_program, &event.to_bytes())?;

    Ok(())
}

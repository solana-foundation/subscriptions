use codama::CodamaType;
use core::mem::{size_of, transmute};
use pinocchio::{cpi::Seed, error::ProgramError, AccountView, Address, ProgramResult};

use crate::{
    find_managed_delegatee_pda, helpers::system::resolve_optional_payer, state::managed_delegatee::ManagedDelegatee,
    AccountCheck, ProgramAccount, ProgramAccountInit, SignerAccount, SubscriptionsError, SystemAccount,
    WritableAccount,
};

/// Instruction data payload for creating a [`ManagedDelegatee`].
#[repr(C, packed)]
#[derive(Debug, Clone, CodamaType)]
pub struct CreateManagedDelegateeData {
    /// Owner-chosen identifier, part of the PDA seeds.
    #[codama(display(label = "ID"))]
    pub id: u32,
    /// The operator key allowed to pull. Zero means owner only.
    pub puller: Address,
    /// The wallet that must own the receiving token account. Zero means any.
    pub destination: Address,
}

impl CreateManagedDelegateeData {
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

/// Validated accounts for the [`CreateManagedDelegatee`](crate::SubscriptionsInstruction::CreateManagedDelegatee) instruction.
pub struct CreateManagedDelegateeAccounts<'a> {
    pub owner: &'a AccountView,
    pub managed_delegatee: &'a mut AccountView,
    pub system_program: &'a AccountView,
    /// The account funding rent. Defaults to `owner` if no extra account is provided.
    pub payer: &'a AccountView,
}

impl<'a> TryFrom<&'a mut [AccountView]> for CreateManagedDelegateeAccounts<'a> {
    type Error = ProgramError;

    fn try_from(accounts: &'a mut [AccountView]) -> Result<Self, Self::Error> {
        let [owner, managed_delegatee, system_program, rem @ ..] = accounts else {
            return Err(SubscriptionsError::NotEnoughAccountKeys.into());
        };

        SignerAccount::check(owner)?;
        WritableAccount::check(owner)?;
        WritableAccount::check(managed_delegatee)?;
        SystemAccount::check(system_program)?;

        let payer = resolve_optional_payer(owner, rem)?;

        Ok(Self { owner, managed_delegatee, system_program, payer })
    }
}

/// Instruction discriminator byte for `CreateManagedDelegatee`.
pub const DISCRIMINATOR: &u8 = &19;

/// Creates a [`ManagedDelegatee`] PDA owned by the signer.
pub fn process(accounts: &mut [AccountView], data: &CreateManagedDelegateeData) -> ProgramResult {
    let accounts = CreateManagedDelegateeAccounts::try_from(accounts)?;

    if accounts.managed_delegatee.data_len() > 0 {
        return Err(SubscriptionsError::ManagedDelegateeAlreadyExists.into());
    }

    let owner = accounts.owner.address();
    let id = data.id;
    let (expected_pda, bump) = find_managed_delegatee_pda(owner, id);
    if expected_pda != *accounts.managed_delegatee.address() {
        return Err(SubscriptionsError::InvalidManagedDelegateePda.into());
    }

    let id_bytes = id.to_le_bytes();
    let bump_bytes = [bump];
    let seeds = [
        Seed::from(ManagedDelegatee::SEED),
        Seed::from(owner.as_ref()),
        Seed::from(&id_bytes[..]),
        Seed::from(&bump_bytes[..]),
    ];
    ProgramAccount::init(accounts.payer, accounts.managed_delegatee, &seeds, ManagedDelegatee::LEN)?;

    let mut account_data = accounts.managed_delegatee.try_borrow_mut()?;
    ManagedDelegatee::init(&mut account_data, bump, owner, id, &data.puller, &data.destination)
}

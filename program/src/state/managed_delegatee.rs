//! Managed delegatee account.

use codama::CodamaAccount;
use core::mem::{size_of, transmute};
use pinocchio::{error::ProgramError, Address};

use crate::{state::common::AccountDiscriminator, state::versioning::CURRENT_VERSION, SubscriptionsError};

/// A delegatee whose operator key and receiving wallet are set by an owner.
///
/// A fixed or recurring delegation binds to it by naming this PDA as its
/// `delegatee`. Pulls then go through
/// [`TransferManaged`](crate::SubscriptionsInstruction::TransferManaged), signed
/// by the `puller` or the `owner`, into a token account owned by `destination`.
///
/// **PDA seeds:** `["managed_delegatee", owner, id]`
#[repr(C, packed)]
#[derive(CodamaAccount)]
#[codama(seed(type = string(utf8), value = "managed_delegatee"))]
#[codama(seed(name = "owner", type = public_key))]
#[codama(seed(name = "id", type = number(u32)))]
pub struct ManagedDelegatee {
    /// Account type discriminator ([`AccountDiscriminator::ManagedDelegatee`]).
    pub discriminator: u8,
    /// Schema version, currently always [`CURRENT_VERSION`].
    pub version: u8,
    /// PDA bump seed.
    pub bump: u8,
    /// The admin that sets `puller` and `destination`. May always pull.
    pub owner: Address,
    /// Owner-chosen identifier, so one owner can hold several.
    pub id: u32,
    /// The operator key allowed to pull. Zero means owner only.
    pub puller: Address,
    /// The wallet that must own the receiving token account. Zero means any.
    pub destination: Address,
}

pub const MANAGED_DELEGATEE_LEN_V1: usize = 103;
const _: () = assert!(ManagedDelegatee::LEN == MANAGED_DELEGATEE_LEN_V1);

impl ManagedDelegatee {
    /// Total serialized size in bytes.
    pub const LEN: usize = size_of::<Self>();

    /// PDA seed prefix.
    pub const SEED: &'static [u8] = b"managed_delegatee";

    /// Initializes a freshly created account.
    pub fn init(
        bytes: &mut [u8],
        bump: u8,
        owner: &Address,
        id: u32,
        puller: &Address,
        destination: &Address,
    ) -> Result<(), ProgramError> {
        if bytes.len() != Self::LEN {
            return Err(SubscriptionsError::InvalidAccountData.into());
        }
        let account = unsafe { &mut *transmute::<*mut u8, *mut Self>(bytes.as_mut_ptr()) };
        account.discriminator = AccountDiscriminator::ManagedDelegatee as u8;
        account.version = CURRENT_VERSION;
        account.bump = bump;
        account.owner = *owner;
        account.id = id;
        account.puller = *puller;
        account.destination = *destination;
        Ok(())
    }

    /// Deserializes an immutable reference from raw account data.
    pub fn load(bytes: &[u8]) -> Result<&Self, ProgramError> {
        Self::check_bytes(bytes)?;
        Ok(unsafe { &*transmute::<*const u8, *const Self>(bytes.as_ptr()) })
    }

    /// Deserializes a mutable reference from raw account data.
    pub fn load_mut(bytes: &mut [u8]) -> Result<&mut Self, ProgramError> {
        Self::check_bytes(bytes)?;
        Ok(unsafe { &mut *transmute::<*mut u8, *mut Self>(bytes.as_mut_ptr()) })
    }

    fn check_bytes(bytes: &[u8]) -> Result<(), ProgramError> {
        if bytes.len() != Self::LEN {
            return Err(SubscriptionsError::InvalidAccountData.into());
        }
        if bytes[0] != AccountDiscriminator::ManagedDelegatee as u8 {
            return Err(SubscriptionsError::InvalidAccountDiscriminator.into());
        }
        Ok(())
    }

    /// Checks that `caller` is the owner or a non-zero `puller`.
    pub fn can_pull(&self, caller: &Address) -> Result<(), ProgramError> {
        if *caller == self.owner || (self.puller != Address::default() && *caller == self.puller) {
            return Ok(());
        }
        Err(SubscriptionsError::Unauthorized.into())
    }

    /// Checks that `receiver_owner` matches `destination`, unless it is zero.
    pub fn check_destination(&self, receiver_owner: &Address) -> Result<(), ProgramError> {
        if self.destination == Address::default() || *receiver_owner == self.destination {
            return Ok(());
        }
        Err(SubscriptionsError::UnauthorizedDestination.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(byte: u8) -> Address {
        Address::new_from_array([byte; 32])
    }

    fn make(owner: Address, puller: Address, destination: Address) -> std::vec::Vec<u8> {
        let mut bytes = vec![0u8; ManagedDelegatee::LEN];
        ManagedDelegatee::init(&mut bytes, 255, &owner, 7, &puller, &destination).unwrap();
        bytes
    }

    #[test]
    fn zero_puller_is_owner_only() {
        let bytes = make(addr(1), Address::default(), Address::default());
        let md = ManagedDelegatee::load(&bytes).unwrap();
        md.can_pull(&addr(1)).unwrap();
        assert!(md.can_pull(&Address::default()).is_err());
        assert!(md.can_pull(&addr(2)).is_err());
    }

    #[test]
    fn puller_and_owner_can_pull() {
        let bytes = make(addr(1), addr(2), Address::default());
        let md = ManagedDelegatee::load(&bytes).unwrap();
        md.can_pull(&addr(1)).unwrap();
        md.can_pull(&addr(2)).unwrap();
        assert!(md.can_pull(&addr(3)).is_err());
    }

    #[test]
    fn zero_destination_allows_any() {
        let bytes = make(addr(1), addr(2), Address::default());
        let md = ManagedDelegatee::load(&bytes).unwrap();
        md.check_destination(&addr(9)).unwrap();
    }

    #[test]
    fn set_destination_binds_receiver() {
        let bytes = make(addr(1), addr(2), addr(3));
        let md = ManagedDelegatee::load(&bytes).unwrap();
        md.check_destination(&addr(3)).unwrap();
        assert!(md.check_destination(&addr(2)).is_err());
        assert!(md.check_destination(&Address::default()).is_err());
    }

    #[test]
    fn load_rejects_wrong_discriminator() {
        let mut bytes = make(addr(1), addr(2), addr(3));
        bytes[0] = AccountDiscriminator::Plan as u8;
        assert!(ManagedDelegatee::load(&bytes).is_err());
    }
}

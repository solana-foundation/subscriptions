use core::mem::size_of;

use alloc::vec::Vec;
use codama::CodamaEvent;
use pinocchio::Address;

use crate::event_engine::{EventDiscriminator, EventDiscriminators, EventSerialize};

/// Emitted when a managed delegatee owner replaces its puller or destination.
#[repr(C, packed)]
#[derive(CodamaEvent)]
// EVENT_IX_TAG_LE @0, EventDiscriminators::ManagedDelegateeUpdated @8
#[codama(discriminator(bytes = [228, 69, 165, 46, 81, 203, 154, 29], offset = 0))]
#[codama(discriminator(bytes = [7], offset = 8))]
pub struct ManagedDelegateeUpdatedEvent {
    /// The managed delegatee PDA that was updated.
    pub managed_delegatee: Address,
    /// The managed delegatee owner.
    pub owner: Address,
    /// The new puller. Zero means owner only.
    pub puller: Address,
    /// The new destination. Zero means any.
    pub destination: Address,
}

impl ManagedDelegateeUpdatedEvent {
    /// Wire-format payload size (excluding tag and discriminator).
    pub const DATA_LEN: usize = size_of::<Self>();

    /// Constructs a new event.
    pub fn new(managed_delegatee: Address, owner: Address, puller: Address, destination: Address) -> Self {
        Self { managed_delegatee, owner, puller, destination }
    }
}

impl EventDiscriminator for ManagedDelegateeUpdatedEvent {
    const DISCRIMINATOR: u8 = EventDiscriminators::ManagedDelegateeUpdated as u8;
}

impl EventSerialize for ManagedDelegateeUpdatedEvent {
    const DATA_LEN: usize = Self::DATA_LEN;

    fn write_inner(&self, writer: &mut Vec<u8>) {
        writer.extend_from_slice(self.managed_delegatee.as_ref());
        writer.extend_from_slice(self.owner.as_ref());
        writer.extend_from_slice(self.puller.as_ref());
        writer.extend_from_slice(self.destination.as_ref());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::Event;
    use crate::tests::events::decode_event;

    #[test]
    fn roundtrip() {
        let addrs: [Address; 4] = core::array::from_fn(|i| Address::new_from_array([i as u8 + 1; 32]));
        let event = ManagedDelegateeUpdatedEvent::new(addrs[0], addrs[1], addrs[2], addrs[3]);
        let bytes = event.to_bytes();

        match decode_event(&bytes).unwrap() {
            Event::ManagedDelegateeUpdated(e) => {
                assert_eq!(e.managed_delegatee, addrs[0]);
                assert_eq!(e.owner, addrs[1]);
                assert_eq!(e.puller, addrs[2]);
                assert_eq!(e.destination, addrs[3]);
            }
            _ => panic!("expected ManagedDelegateeUpdated event"),
        }
    }
}

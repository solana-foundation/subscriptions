use pinocchio::{account::AccountView, entrypoint, Address, ProgramResult};

use crate::instructions::{
    cancel_subscription, cancel_subscription_now, close_subscription_authority, create_fixed_delegation,
    create_managed_delegatee, create_plan, create_recurring_delegation, delete_plan, emit_event,
    initialize_subscription_authority, reclaim_excess_rent, resume_subscription, revoke_abandoned_delegation,
    revoke_abandoned_subscription, revoke_delegation, revoke_subscription_authority, subscribe,
    transfer_fixed_delegation, transfer_managed, transfer_recurring_delegation, transfer_subscription,
    update_managed_delegatee, update_plan, SubscriptionsInstruction,
};

entrypoint!(process_instruction);

pub fn process_instruction(
    _program_id: &Address,
    accounts: &mut [AccountView],
    instruction_data: &[u8],
) -> ProgramResult {
    let instruction = SubscriptionsInstruction::from_bytes(instruction_data)?;

    match instruction {
        SubscriptionsInstruction::InitSubscriptionAuthority => initialize_subscription_authority::process(accounts),
        SubscriptionsInstruction::CreateFixedDelegation(data) => create_fixed_delegation::process(accounts, &data),
        SubscriptionsInstruction::CreateRecurringDelegation(data) => {
            create_recurring_delegation::process(accounts, &data)
        }
        SubscriptionsInstruction::RevokeDelegation => revoke_delegation::process(accounts),
        SubscriptionsInstruction::TransferFixed(data) => transfer_fixed_delegation::process(accounts, &data),
        SubscriptionsInstruction::TransferRecurring(data) => transfer_recurring_delegation::process(accounts, &data),
        SubscriptionsInstruction::CloseSubscriptionAuthority => close_subscription_authority::process(accounts),
        SubscriptionsInstruction::CreatePlan(data) => create_plan::process(accounts, &data),
        SubscriptionsInstruction::UpdatePlan(data) => update_plan::process(accounts, &data),
        SubscriptionsInstruction::DeletePlan => delete_plan::process(accounts),
        SubscriptionsInstruction::TransferSubscription(data) => transfer_subscription::process(accounts, &data),
        SubscriptionsInstruction::Subscribe(data) => subscribe::process(accounts, &data),
        SubscriptionsInstruction::CancelSubscription => cancel_subscription::process(accounts),
        SubscriptionsInstruction::CancelSubscriptionNow(data) => cancel_subscription_now::process(accounts, &data),
        SubscriptionsInstruction::ResumeSubscription(data) => resume_subscription::process(accounts, &data),
        SubscriptionsInstruction::RevokeSubscriptionAuthority => revoke_subscription_authority::process(accounts),
        SubscriptionsInstruction::RevokeAbandonedDelegation => revoke_abandoned_delegation::process(accounts),
        SubscriptionsInstruction::RevokeAbandonedSubscription => revoke_abandoned_subscription::process(accounts),
        SubscriptionsInstruction::ReclaimExcessRent => reclaim_excess_rent::process(accounts),
        SubscriptionsInstruction::CreateManagedDelegatee(data) => create_managed_delegatee::process(accounts, &data),
        SubscriptionsInstruction::UpdateManagedDelegatee(data) => update_managed_delegatee::process(accounts, &data),
        SubscriptionsInstruction::TransferManaged(data) => transfer_managed::process(accounts, &data),
        SubscriptionsInstruction::EmitEvent => emit_event::process(accounts),
    }
}

//! Instruction definitions and dispatch for the subscriptions program.
//!
//! Each instruction variant carries its own discriminator (the first byte of
//! instruction data) and, where applicable, an inline data payload. The Codama
//! annotations on each variant describe the required accounts.

pub mod cancel_subscription;
pub mod cancel_subscription_now;
pub mod close_subscription_authority;
pub mod create_fixed_delegation;
pub mod create_managed_delegatee;
pub use create_fixed_delegation::CreateFixedDelegationData;
pub mod create_plan;
pub mod create_recurring_delegation;
pub mod delete_plan;
pub mod subscribe;
pub mod update_managed_delegatee;
pub mod update_plan;
pub use create_recurring_delegation::CreateRecurringDelegationData;
pub mod emit_event;
pub mod helpers;
pub mod initialize_subscription_authority;
pub mod reclaim_excess_rent;
pub mod resume_subscription;
pub mod revoke_abandoned_delegation;
pub mod revoke_abandoned_subscription;
pub mod revoke_delegation;
pub mod revoke_subscription_authority;
pub mod transfer_fixed_delegation;
pub mod transfer_managed;
pub mod transfer_recurring_delegation;
pub mod transfer_subscription;

pub use helpers::*;

use core::fmt;

use codama::CodamaInstructions;
use pinocchio::error::ProgramError;

use crate::event_engine::EMIT_EVENT_IX_DISC;
use crate::instructions::cancel_subscription_now::CancelSubscriptionNowData;
use crate::instructions::create_managed_delegatee::CreateManagedDelegateeData;
use crate::instructions::create_plan::PlanData;
use crate::instructions::resume_subscription::ResumeData;
use crate::instructions::subscribe::SubscribeData;
use crate::instructions::update_managed_delegatee::UpdateManagedDelegateeData;
use crate::instructions::update_plan::UpdatePlanData;
use crate::SubscriptionsError;

/// All instructions supported by the subscriptions program.
///
/// The discriminator byte (`repr(u8)` value) is serialized as the first byte of
/// instruction data. Codama `#[codama(account(...))]` annotations describe the
/// expected account list for each variant.
#[derive(Debug, CodamaInstructions)]
#[repr(u8)]
#[allow(clippy::large_enum_variant)]
pub enum SubscriptionsInstruction {
    #[codama(account(name = "owner", signer, writable, docs = "The owner of the subscription-authority program"))]
    #[codama(account(
        name = "subscription_authority",
        writable,
        docs = "The subscription_authority PDA that will be the delegate instance for this token",
        default_value = pda("subscriptionAuthority", [seed("user", account("owner")), seed("tokenMint", account("token_mint"))])
    ))]
    #[codama(account(
        name = "token_mint",
        docs = "The token mint that we are creating a subscription-authority account for"
    ))]
    #[codama(account(name = "user_ata", writable, docs = "The ata that we are setting up delegation for"))]
    #[codama(account(
        name = "system_program", display(skip = always),
        docs = "The system program",
        default_value = program("system")
    ))]
    #[codama(account(name = "token_program", display(skip = always), docs = "Token program"))]
    #[codama(account(
        name = "payer",
        signer,
        writable,
        optional,
        docs = "Optional sponsor that funds the account rent. Defaults to the owner/signer when omitted."
    ))]
    #[codama(optional_account_strategy = omitted)]
    #[codama(display(
        intent = "Grant spending authority",
        interpolated_intent = "Allow the subscriptions program to spend ${accounts.tokenMint} from ${accounts.userAta}"
    ))]
    InitSubscriptionAuthority = 0,

    #[codama(account(name = "delegator", signer, writable, docs = "The user creating the delegation"))]
    #[codama(account(name = "subscription_authority", docs = "The subscription_authority PDA for this token"))]
    #[codama(account(name = "delegation_account", writable, docs = "The fixed delegation PDA being created"))]
    #[codama(account(name = "delegatee", docs = "The user receiving delegation rights"))]
    #[codama(account(
        name = "system_program", display(skip = always),
        docs = "The system program",
        default_value = program("system")
    ))]
    #[codama(account(
        name = "payer",
        signer,
        writable,
        optional,
        docs = "Optional sponsor that funds the account rent. Defaults to the delegator/signer when omitted."
    ))]
    #[codama(optional_account_strategy = omitted)]
    #[codama(display(
        intent = "Create fixed delegation",
        interpolated_intent = "Allow ${accounts.delegatee} to spend a fixed amount"
    ))]
    CreateFixedDelegation(
        #[codama(name = "fixed_delegation")]
        #[codama(display(flatten))]
        CreateFixedDelegationData,
    ) = 1,

    #[codama(account(name = "delegator", signer, writable, docs = "The user creating the delegation"))]
    #[codama(account(name = "subscription_authority", docs = "The subscription_authority PDA for this token"))]
    #[codama(account(name = "delegation_account", writable, docs = "The recurring delegation PDA being created"))]
    #[codama(account(name = "delegatee", docs = "The user receiving delegation rights"))]
    #[codama(account(
        name = "system_program", display(skip = always),
        docs = "The system program",
        default_value = program("system")
    ))]
    #[codama(account(
        name = "payer",
        signer,
        writable,
        optional,
        docs = "Optional sponsor that funds the account rent. Defaults to the delegator/signer when omitted."
    ))]
    #[codama(optional_account_strategy = omitted)]
    #[codama(display(
        intent = "Create recurring delegation",
        interpolated_intent = "Allow ${accounts.delegatee} to spend a recurring amount"
    ))]
    CreateRecurringDelegation(
        #[codama(name = "recurring_delegation")]
        #[codama(display(flatten))]
        CreateRecurringDelegationData,
    ) = 2,

    #[codama(account(
        name = "authority",
        signer,
        writable,
        docs = "The delegator revoking the delegation (receives rent)"
    ))]
    #[codama(account(name = "delegation_account", writable, docs = "The delegation PDA to close"))]
    #[codama(display(
        intent = "Revoke delegation",
        interpolated_intent = "Revoke delegation ${accounts.delegationAccount}"
    ))]
    RevokeDelegation = 3,

    #[codama(account(name = "delegation_pda", writable, docs = "The fixed delegation PDA to transfer from"))]
    #[codama(account(name = "subscription_authority", docs = "The subscription-authority PDA"))]
    #[codama(account(name = "delegator_ata", writable, docs = "The delegator's ATA to transfer from"))]
    #[codama(account(name = "receiver_ata", writable, docs = "The receiver's ATA to transfer to"))]
    #[codama(account(name = "token_mint", docs = "The token mint"))]
    #[codama(account(name = "token_program", display(skip = always), docs = "Token program"))]
    #[codama(account(name = "delegatee", signer, docs = "The delegatee signing the transfer"))]
    #[codama(account(
        name = "event_authority", display(skip = always),
        docs = "The event authority PDA",
        default_value = pda("eventAuthority")
    ))]
    #[codama(account(
        name = "self_program", display(skip = always),
        docs = "This program (for self-CPI)",
        default_value = public_key("De1egAFMkMWZSN5rYXRj9CAdheBamobVNubTsi9avR44")
    ))]
    #[codama(display(
        intent = "Transfer (fixed delegation)",
        interpolated_intent = "Transfer to ${accounts.receiverAta} under a fixed delegation"
    ))]
    TransferFixed(
        #[codama(name = "transfer_data")]
        #[codama(display(flatten))]
        TransferData,
    ) = 4,

    #[codama(account(name = "delegation_pda", writable, docs = "The recurring delegation PDA to transfer from"))]
    #[codama(account(name = "subscription_authority", docs = "The subscription-authority PDA"))]
    #[codama(account(name = "delegator_ata", writable, docs = "The delegator's ATA to transfer from"))]
    #[codama(account(name = "receiver_ata", writable, docs = "The receiver's ATA to transfer to"))]
    #[codama(account(name = "token_mint", docs = "The token mint"))]
    #[codama(account(name = "token_program", display(skip = always), docs = "Token program"))]
    #[codama(account(name = "delegatee", signer, docs = "The delegatee signing the transfer"))]
    #[codama(account(
        name = "event_authority", display(skip = always),
        docs = "The event authority PDA",
        default_value = pda("eventAuthority")
    ))]
    #[codama(account(
        name = "self_program", display(skip = always),
        docs = "This program (for self-CPI)",
        default_value = public_key("De1egAFMkMWZSN5rYXRj9CAdheBamobVNubTsi9avR44")
    ))]
    #[codama(display(
        intent = "Transfer (recurring delegation)",
        interpolated_intent = "Transfer to ${accounts.receiverAta} under a recurring delegation"
    ))]
    TransferRecurring(
        #[codama(name = "transfer_data")]
        #[codama(display(flatten))]
        TransferData,
    ) = 5,

    #[codama(account(
        name = "user",
        signer,
        writable,
        docs = "The user who owns the SubscriptionAuthority PDA (receives rent)"
    ))]
    #[codama(account(name = "subscription_authority", writable, docs = "The SubscriptionAuthority PDA to close"))]
    #[codama(account(
        name = "receiver",
        writable,
        optional,
        docs = "Optional rent recipient, required when the recorded payer differs from the user. Must match the stored payer."
    ))]
    #[codama(optional_account_strategy = omitted)]
    #[codama(display(
        intent = "Close spending authority",
        interpolated_intent = "Close spending authority ${accounts.subscriptionAuthority}"
    ))]
    CloseSubscriptionAuthority = 6,

    #[codama(account(name = "merchant", signer, writable, docs = "The merchant creating the plan"))]
    #[codama(account(name = "plan_pda", writable, docs = "The plan PDA being created"))]
    #[codama(account(name = "token_mint", docs = "The token mint"))]
    #[codama(account(
        name = "system_program", display(skip = always),
        docs = "The system program",
        default_value = program("system")
    ))]
    #[codama(account(
        name = "token_program", display(skip = always),
        docs = "The token program",
        default_value = program("token")
    ))]
    #[codama(account(
        name = "payer",
        signer,
        writable,
        optional,
        docs = "Optional sponsor that funds the plan rent. Defaults to the merchant/signer when omitted; delete_plan refunds the owner, not the payer."
    ))]
    #[codama(optional_account_strategy = omitted)]
    #[codama(display(
        intent = "Create plan",
        interpolated_intent = "Create a subscription plan for ${accounts.tokenMint}"
    ))]
    CreatePlan(
        #[codama(name = "plan_data")]
        #[codama(display(flatten))]
        PlanData,
    ) = 7,

    #[codama(account(name = "owner", signer, docs = "The plan owner updating the plan"))]
    #[codama(account(name = "plan_pda", writable, docs = "The plan PDA being updated"))]
    #[codama(account(
        name = "event_authority", display(skip = always),
        docs = "The event authority PDA",
        default_value = pda("eventAuthority")
    ))]
    #[codama(account(
        name = "self_program", display(skip = always),
        docs = "This program (for self-CPI)",
        default_value = public_key("De1egAFMkMWZSN5rYXRj9CAdheBamobVNubTsi9avR44")
    ))]
    #[codama(display(intent = "Update plan", interpolated_intent = "Update plan ${accounts.planPda}"))]
    UpdatePlan(
        #[codama(name = "update_plan_data")]
        #[codama(display(flatten))]
        UpdatePlanData,
    ) = 8,

    #[codama(account(name = "owner", signer, writable, docs = "The plan owner deleting the plan (receives rent)"))]
    #[codama(account(name = "plan_pda", writable, docs = "The plan PDA being deleted"))]
    #[codama(display(intent = "Delete plan", interpolated_intent = "Delete plan ${accounts.planPda}"))]
    DeletePlan = 9,

    #[codama(account(name = "subscription_pda", writable, docs = "The subscription delegation PDA"))]
    #[codama(account(name = "plan_pda", docs = "The plan PDA"))]
    #[codama(account(name = "subscription_authority", docs = "The subscription-authority PDA"))]
    #[codama(account(name = "delegator_ata", writable, docs = "The delegator's ATA to transfer from"))]
    #[codama(account(name = "receiver_ata", writable, docs = "The receiver's ATA to transfer to"))]
    #[codama(account(name = "caller", signer, docs = "The authorized puller (plan owner or whitelisted)"))]
    #[codama(account(name = "token_mint", docs = "The token mint"))]
    #[codama(account(name = "token_program", display(skip = always), docs = "Token program"))]
    #[codama(account(
        name = "event_authority", display(skip = always),
        docs = "The event authority PDA",
        default_value = pda("eventAuthority")
    ))]
    #[codama(account(
        name = "self_program", display(skip = always),
        docs = "This program (for self-CPI)",
        default_value = public_key("De1egAFMkMWZSN5rYXRj9CAdheBamobVNubTsi9avR44")
    ))]
    #[codama(display(
        intent = "Collect subscription payment",
        interpolated_intent = "Collect a subscription payment to ${accounts.receiverAta}"
    ))]
    TransferSubscription(
        #[codama(name = "transfer_data")]
        #[codama(display(flatten))]
        TransferData,
    ) = 10,

    #[codama(account(
        name = "subscriber",
        signer,
        writable,
        docs = "The subscriber creating the subscription (pays rent)"
    ))]
    #[codama(account(name = "merchant", docs = "The merchant who owns the plan"))]
    #[codama(account(name = "plan_pda", docs = "The plan PDA to subscribe to"))]
    #[codama(account(
        name = "subscription_pda",
        writable,
        docs = "The subscription PDA being created",
        default_value = pda("subscriptionDelegation", [seed("planPda", account("plan_pda")), seed("subscriber", account("subscriber"))])
    ))]
    #[codama(account(
        name = "subscription_authority_pda",
        docs = "The subscriber's SubscriptionAuthority PDA for the plan's mint"
    ))]
    #[codama(account(
        name = "system_program", display(skip = always),
        docs = "The system program",
        default_value = program("system")
    ))]
    #[codama(account(
        name = "event_authority", display(skip = always),
        docs = "The event authority PDA",
        default_value = pda("eventAuthority")
    ))]
    #[codama(account(
        name = "self_program", display(skip = always),
        docs = "This program (for self-CPI)",
        default_value = public_key("De1egAFMkMWZSN5rYXRj9CAdheBamobVNubTsi9avR44")
    ))]
    #[codama(account(
        name = "payer",
        signer,
        writable,
        optional,
        docs = "Optional sponsor that funds the account rent. Defaults to the subscriber/signer when omitted."
    ))]
    #[codama(optional_account_strategy = omitted)]
    #[codama(display(intent = "Subscribe", interpolated_intent = "Subscribe to a plan from ${accounts.merchant}"))]
    Subscribe(
        #[codama(name = "subscribe_data")]
        #[codama(display(flatten))]
        SubscribeData,
    ) = 11,

    #[codama(account(name = "subscriber", signer, docs = "The subscriber cancelling the subscription"))]
    #[codama(account(name = "plan_pda", docs = "The plan PDA for the subscription"))]
    #[codama(account(
        name = "subscription_pda",
        writable,
        docs = "The subscription PDA being cancelled",
        default_value = pda("subscriptionDelegation", [seed("planPda", account("plan_pda")), seed("subscriber", account("subscriber"))])
    ))]
    #[codama(account(
        name = "event_authority", display(skip = always),
        docs = "The event authority PDA",
        default_value = pda("eventAuthority")
    ))]
    #[codama(account(
        name = "self_program", display(skip = always),
        docs = "This program (for self-CPI)",
        default_value = public_key("De1egAFMkMWZSN5rYXRj9CAdheBamobVNubTsi9avR44")
    ))]
    #[codama(display(
        intent = "Cancel subscription",
        interpolated_intent = "Cancel subscription to plan ${accounts.planPda}"
    ))]
    CancelSubscription = 12,

    #[codama(account(name = "subscriber", signer, docs = "The subscriber resuming the subscription"))]
    #[codama(account(name = "plan_pda", docs = "The plan PDA for the subscription"))]
    #[codama(account(
        name = "subscription_pda",
        writable,
        docs = "The subscription PDA being resumed",
        default_value = pda("subscriptionDelegation", [seed("planPda", account("plan_pda")), seed("subscriber", account("subscriber"))])
    ))]
    #[codama(account(
        name = "subscription_authority",
        docs = "The subscriber's SubscriptionAuthority PDA for the plan's mint"
    ))]
    #[codama(account(
        name = "event_authority", display(skip = always),
        docs = "The event authority PDA",
        default_value = pda("eventAuthority")
    ))]
    #[codama(account(
        name = "self_program", display(skip = always),
        docs = "This program (for self-CPI)",
        default_value = public_key("De1egAFMkMWZSN5rYXRj9CAdheBamobVNubTsi9avR44")
    ))]
    #[codama(display(
        intent = "Resume subscription",
        interpolated_intent = "Resume subscription to plan ${accounts.planPda}"
    ))]
    ResumeSubscription(
        #[codama(name = "resume_data")]
        #[codama(display(flatten))]
        ResumeData,
    ) = 13,

    #[codama(account(
        name = "user",
        signer,
        writable,
        docs = "The ATA owner: revokes the program's delegate and, when still open, closes the SubscriptionAuthority PDA (receives rent when self-funded)"
    ))]
    #[codama(account(name = "user_ata", writable, docs = "The user's ATA whose delegate is being revoked"))]
    #[codama(account(name = "token_mint", docs = "The token mint of the user's ATA"))]
    #[codama(account(name = "token_program", display(skip = always), docs = "Token program"))]
    #[codama(account(
        name = "subscription_authority",
        writable,
        docs = "The SubscriptionAuthority PDA. Closed when still open; ignored when already closed.",
        default_value = pda("subscriptionAuthority", [seed("user", account("user")), seed("tokenMint", account("token_mint"))])
    ))]
    #[codama(account(
        name = "receiver",
        writable,
        optional,
        docs = "Optional rent recipient, required when the SubscriptionAuthority is still open and its recorded payer differs from the user. Must match the stored payer."
    ))]
    #[codama(optional_account_strategy = omitted)]
    #[codama(display(
        intent = "Revoke spending authority",
        interpolated_intent = "Revoke the subscriptions program's spending authority over ${accounts.userAta}"
    ))]
    RevokeSubscriptionAuthority = 14,

    #[codama(account(name = "payer", signer, writable, docs = "The recorded payer reclaiming rent"))]
    #[codama(account(name = "delegation_account", writable, docs = "The fixed or recurring delegation PDA to close"))]
    #[codama(account(
        name = "subscription_authority",
        docs = "The delegation's recorded SubscriptionAuthority PDA (may be closed)"
    ))]
    #[codama(display(
        intent = "Revoke abandoned delegation",
        interpolated_intent = "Revoke abandoned delegation ${accounts.delegationAccount}"
    ))]
    RevokeAbandonedDelegation = 15,

    #[codama(account(name = "payer", signer, writable, docs = "The recorded payer reclaiming rent"))]
    #[codama(account(name = "subscription_account", writable, docs = "The abandoned subscription PDA to close"))]
    #[codama(account(
        name = "subscription_authority",
        docs = "The subscriber's recorded SubscriptionAuthority PDA for the plan's mint (may be closed)"
    ))]
    #[codama(account(name = "plan_pda", docs = "The plan the subscription belongs to; provides the mint"))]
    #[codama(display(
        intent = "Revoke abandoned subscription",
        interpolated_intent = "Revoke abandoned subscription ${accounts.subscriptionAccount}"
    ))]
    RevokeAbandonedSubscription = 16,

    #[codama(account(name = "subscriber", signer, docs = "The subscriber cancelling the subscription"))]
    #[codama(account(
        name = "merchant",
        signer,
        docs = "The owner of the subscription plan approving immediate cancellation"
    ))]
    #[codama(account(name = "plan_pda", docs = "The plan PDA for the subscription"))]
    #[codama(account(
        name = "subscription_pda",
        writable,
        docs = "The subscription PDA being cancelled immediately",
        default_value = pda("subscriptionDelegation", [seed("planPda", account("plan_pda")), seed("subscriber", account("subscriber"))])
    ))]
    #[codama(account(
        name = "event_authority", display(skip = always),
        docs = "The event authority PDA",
        default_value = pda("eventAuthority")
    ))]
    #[codama(account(
        name = "self_program", display(skip = always),
        docs = "This program (for self-CPI)",
        default_value = public_key("De1egAFMkMWZSN5rYXRj9CAdheBamobVNubTsi9avR44")
    ))]
    #[codama(display(
        intent = "Cancel subscription now",
        interpolated_intent = "Cancel subscription to ${accounts.merchant} plan immediately"
    ))]
    CancelSubscriptionNow(
        #[codama(name = "cancel_subscription_now_data")]
        #[codama(display(flatten))]
        CancelSubscriptionNowData,
    ) = 17,

    #[codama(account(
        name = "target_account",
        writable,
        docs = "The program-owned PDA holding lamports above the rent-exempt minimum"
    ))]
    #[codama(account(
        name = "receiver",
        writable,
        docs = "The account receiving the excess lamports. Must match the payer recorded on the target account, or its owner for a plan or managed delegatee."
    ))]
    #[codama(display(
        intent = "Reclaim excess rent",
        interpolated_intent = "Reclaim excess rent from ${accounts.targetAccount} to ${accounts.receiver}"
    ))]
    ReclaimExcessRent = 18,

    #[codama(account(name = "owner", signer, writable, docs = "The admin creating and owning the managed delegatee"))]
    #[codama(account(name = "managed_delegatee", writable, docs = "The managed delegatee PDA being created"))]
    #[codama(account(
        name = "system_program", display(skip = always),
        docs = "The system program",
        default_value = program("system")
    ))]
    #[codama(account(
        name = "payer",
        signer,
        writable,
        optional,
        docs = "Optional sponsor that funds the account rent. Defaults to the owner/signer when omitted."
    ))]
    #[codama(optional_account_strategy = omitted)]
    #[codama(display(
        intent = "Create managed delegatee",
        interpolated_intent = "Create managed delegatee ${accounts.managedDelegatee}"
    ))]
    CreateManagedDelegatee(
        #[codama(name = "create_managed_delegatee_data")]
        #[codama(display(flatten))]
        CreateManagedDelegateeData,
    ) = 19,

    #[codama(account(name = "owner", signer, docs = "The managed delegatee owner"))]
    #[codama(account(name = "managed_delegatee", writable, docs = "The managed delegatee PDA being updated"))]
    #[codama(account(
        name = "event_authority", display(skip = always),
        docs = "The event authority PDA",
        default_value = pda("eventAuthority")
    ))]
    #[codama(account(
        name = "self_program", display(skip = always),
        docs = "This program (for self-CPI)",
        default_value = public_key("De1egAFMkMWZSN5rYXRj9CAdheBamobVNubTsi9avR44")
    ))]
    #[codama(display(
        intent = "Update managed delegatee",
        interpolated_intent = "Update managed delegatee ${accounts.managedDelegatee}"
    ))]
    UpdateManagedDelegatee(
        #[codama(name = "update_managed_delegatee_data")]
        #[codama(display(flatten))]
        UpdateManagedDelegateeData,
    ) = 20,

    #[codama(account(
        name = "delegation_pda",
        writable,
        docs = "The fixed or recurring delegation PDA to transfer from"
    ))]
    #[codama(account(name = "subscription_authority", docs = "The subscription-authority PDA"))]
    #[codama(account(name = "delegator_ata", writable, docs = "The delegator's ATA to transfer from"))]
    #[codama(account(name = "receiver_ata", writable, docs = "The receiver's ATA to transfer to"))]
    #[codama(account(name = "token_mint", docs = "The token mint"))]
    #[codama(account(name = "token_program", display(skip = always), docs = "Token program"))]
    #[codama(account(
        name = "managed_delegatee",
        docs = "The managed delegatee PDA named as the delegation's delegatee"
    ))]
    #[codama(account(name = "caller", signer, docs = "The managed delegatee's puller or owner"))]
    #[codama(account(
        name = "event_authority", display(skip = always),
        docs = "The event authority PDA",
        default_value = pda("eventAuthority")
    ))]
    #[codama(account(
        name = "self_program", display(skip = always),
        docs = "This program (for self-CPI)",
        default_value = public_key("De1egAFMkMWZSN5rYXRj9CAdheBamobVNubTsi9avR44")
    ))]
    #[codama(display(
        intent = "Transfer (managed delegatee)",
        interpolated_intent = "Transfer to ${accounts.receiverAta} under a managed delegatee"
    ))]
    TransferManaged(
        #[codama(name = "transfer_data")]
        #[codama(display(flatten))]
        TransferData,
    ) = 21,

    #[codama(skip)]
    #[codama(account(
        name = "event_authority", display(skip = always),
        signer,
        docs = "The event authority PDA",
        default_value = pda("eventAuthority")
    ))]
    EmitEvent = 228,
}

impl SubscriptionsInstruction {
    /// Parse a `SubscriptionsInstruction` from raw instruction bytes.
    /// The first byte is the discriminator, followed by instruction-specific data.
    pub fn from_bytes(data: &[u8]) -> Result<Self, ProgramError> {
        let (discriminator, rest) = data.split_first().ok_or(SubscriptionsError::InvalidInstruction)?;

        match discriminator {
            initialize_subscription_authority::DISCRIMINATOR => Ok(Self::InitSubscriptionAuthority),
            create_fixed_delegation::DISCRIMINATOR => {
                let loaded = CreateFixedDelegationData::load(rest)?;
                Ok(Self::CreateFixedDelegation(loaded.clone()))
            }
            create_recurring_delegation::DISCRIMINATOR => {
                let loaded = CreateRecurringDelegationData::load(rest)?;
                Ok(Self::CreateRecurringDelegation(loaded.clone()))
            }
            revoke_delegation::DISCRIMINATOR => Ok(Self::RevokeDelegation),
            transfer_fixed_delegation::DISCRIMINATOR => {
                let loaded = TransferData::load(rest)?;
                Ok(Self::TransferFixed(loaded.clone()))
            }
            transfer_recurring_delegation::DISCRIMINATOR => {
                let loaded = TransferData::load(rest)?;
                Ok(Self::TransferRecurring(loaded.clone()))
            }
            close_subscription_authority::DISCRIMINATOR => Ok(Self::CloseSubscriptionAuthority),
            create_plan::DISCRIMINATOR => {
                let loaded = PlanData::load(rest)?;
                Ok(Self::CreatePlan(loaded.clone()))
            }
            update_plan::DISCRIMINATOR => {
                let loaded = UpdatePlanData::load(rest)?;
                Ok(Self::UpdatePlan(loaded.clone()))
            }
            delete_plan::DISCRIMINATOR => Ok(Self::DeletePlan),
            transfer_subscription::DISCRIMINATOR => {
                let loaded = TransferData::load(rest)?;
                Ok(Self::TransferSubscription(loaded.clone()))
            }
            subscribe::DISCRIMINATOR => {
                let loaded = SubscribeData::load(rest)?;
                Ok(Self::Subscribe(loaded.clone()))
            }
            cancel_subscription::DISCRIMINATOR => Ok(Self::CancelSubscription),
            cancel_subscription_now::DISCRIMINATOR => {
                let loaded = CancelSubscriptionNowData::load(rest)?;
                Ok(Self::CancelSubscriptionNow(loaded.clone()))
            }
            resume_subscription::DISCRIMINATOR => {
                let loaded = ResumeData::load(rest)?;
                Ok(Self::ResumeSubscription(loaded.clone()))
            }
            revoke_subscription_authority::DISCRIMINATOR => Ok(Self::RevokeSubscriptionAuthority),
            revoke_abandoned_delegation::DISCRIMINATOR => Ok(Self::RevokeAbandonedDelegation),
            revoke_abandoned_subscription::DISCRIMINATOR => Ok(Self::RevokeAbandonedSubscription),
            reclaim_excess_rent::DISCRIMINATOR => Ok(Self::ReclaimExcessRent),
            create_managed_delegatee::DISCRIMINATOR => {
                let loaded = CreateManagedDelegateeData::load(rest)?;
                Ok(Self::CreateManagedDelegatee(loaded.clone()))
            }
            update_managed_delegatee::DISCRIMINATOR => {
                let loaded = UpdateManagedDelegateeData::load(rest)?;
                Ok(Self::UpdateManagedDelegatee(loaded.clone()))
            }
            transfer_managed::DISCRIMINATOR => {
                let loaded = TransferData::load(rest)?;
                Ok(Self::TransferManaged(loaded.clone()))
            }
            &EMIT_EVENT_IX_DISC => Ok(Self::EmitEvent),
            _ => Err(SubscriptionsError::InvalidInstruction.into()),
        }
    }
}

impl fmt::Display for SubscriptionsInstruction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InitSubscriptionAuthority => write!(f, "init_subscription_authority"),
            Self::CreateFixedDelegation(_) => write!(f, "create_fixed_delegation"),
            Self::CreateRecurringDelegation(_) => write!(f, "create_recurring_delegation"),
            Self::RevokeDelegation => write!(f, "revoke_delegation"),
            Self::TransferFixed(_) => write!(f, "transfer_fixed"),
            Self::TransferRecurring(_) => write!(f, "transfer_recurring"),
            Self::CloseSubscriptionAuthority => write!(f, "close_subscription_authority"),
            Self::CreatePlan(_) => write!(f, "create_plan"),
            Self::UpdatePlan(_) => write!(f, "update_plan"),
            Self::DeletePlan => write!(f, "delete_plan"),
            Self::TransferSubscription(_) => write!(f, "transfer_subscription"),
            Self::Subscribe(_) => write!(f, "subscribe"),
            Self::CancelSubscription => write!(f, "cancel_subscription"),
            Self::CancelSubscriptionNow(_) => write!(f, "cancel_subscription_now"),
            Self::ResumeSubscription(_) => write!(f, "resume_subscription"),
            Self::RevokeSubscriptionAuthority => write!(f, "revoke_subscription_authority"),
            Self::RevokeAbandonedDelegation => write!(f, "revoke_abandoned_delegation"),
            Self::RevokeAbandonedSubscription => write!(f, "revoke_abandoned_subscription"),
            Self::ReclaimExcessRent => write!(f, "reclaim_excess_rent"),
            Self::CreateManagedDelegatee(_) => write!(f, "create_managed_delegatee"),
            Self::UpdateManagedDelegatee(_) => write!(f, "update_managed_delegatee"),
            Self::TransferManaged(_) => write!(f, "transfer_managed"),
            Self::EmitEvent => write!(f, "emit_event"),
        }
    }
}

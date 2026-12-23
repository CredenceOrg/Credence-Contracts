// SPDX-License-Identifier: Apache-2.0
use credence_errors::ContractError;
use soroban_sdk::{contracttype, panic_with_error, Address, Env, String, Symbol};

use crate::DataKey;

/// Snapshot of pause state (read‑only)
#[contracttype]
#[derive(Clone, Debug, PartialEq)]
pub struct PauseState {
    pub is_paused: bool,
    pub threshold: u32,
    pub signer_count: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PauseAction {
    Pause,
    Unpause,
}

impl PauseAction {
    fn symbol(self, e: &Env) -> Symbol {
        match self {
            Self::Pause => Symbol::new(e, "pause"),
            Self::Unpause => Symbol::new(e, "unpause"),
        }
    }
    fn from_symbol(e: &Env, symbol: Symbol) -> Option<Self> {
        if symbol == Self::Pause.symbol(e) {
            Some(Self::Pause)
        } else if symbol == Self::Unpause.symbol(e) {
            Some(Self::Unpause)
        } else {
            None
        }
    }
}

fn require_admin_auth(e: &Env, admin: &Address) {
    credence_errors::require_admin!(e, admin, DataKey::Admin);
}

pub fn is_paused(e: &Env) -> bool {
    e.storage()
        .instance()
        .get(&DataKey::Paused)
        .unwrap_or(false)
}

pub fn require_not_paused(e: &Env) {
    if is_paused(e) {
        panic_with_error!(e, ContractError::ContractPaused);
    }
}

pub fn set_pause_signer(e: &Env, admin: &Address, signer: &Address, enabled: bool) {
    require_not_paused(e);
    require_admin_auth(e, admin);
    let key = DataKey::PauseSigner(signer.clone());
    let existing: bool = e.storage().instance().get(&key).unwrap_or(false);
    if enabled {
        if !existing {
            e.storage().instance().set(&key, &true);
            let count: u32 = e
                .storage()
                .instance()
                .get(&DataKey::PauseSignerCount)
                .unwrap_or(0);
            e.storage()
                .instance()
                .set(&DataKey::PauseSignerCount, &(count.saturating_add(1)));
            let threshold: u32 = e
                .storage()
                .instance()
                .get(&DataKey::PauseThreshold)
                .unwrap_or(0);
            if threshold == 0 {
                e.storage().instance().set(&DataKey::PauseThreshold, &1_u32);
            }
        }
    } else if existing {
        e.storage().instance().remove(&key);
        let count: u32 = e
            .storage()
            .instance()
            .get(&DataKey::PauseSignerCount)
            .unwrap_or(0);
        e.storage()
            .instance()
            .set(&DataKey::PauseSignerCount, &(count.saturating_sub(1)));
        let threshold: u32 = e
            .storage()
            .instance()
            .get(&DataKey::PauseThreshold)
            .unwrap_or(0);
        let new_count: u32 = e
            .storage()
            .instance()
            .get(&DataKey::PauseSignerCount)
            .unwrap_or(0);
        if threshold > new_count {
            e.storage()
                .instance()
                .set(&DataKey::PauseThreshold, &new_count);
        }
    }
    e.events().publish(
        (Symbol::new(e, "pause_signer_set"), signer.clone()),
        enabled,
    );
}

pub fn set_pause_threshold(e: &Env, admin: &Address, threshold: u32) {
    require_not_paused(e);
    require_admin_auth(e, admin);
    let count: u32 = e
        .storage()
        .instance()
        .get(&DataKey::PauseSignerCount)
        .unwrap_or(0);
    if threshold > count {
        panic_with_error!(e, ContractError::ThresholdExceedsSigners);
    }
    if threshold == 0 && count > 0 {
        panic_with_error!(e, ContractError::InvalidPauseAction);
    }
    e.storage()
        .instance()
        .set(&DataKey::PauseThreshold, &threshold);
    e.events()
        .publish((Symbol::new(e, "pause_threshold_set"),), threshold);
}

fn require_pause_signer(e: &Env, signer: &Address) {
    signer.require_auth();
    let ok: bool = e
        .storage()
        .instance()
        .get(&DataKey::PauseSigner(signer.clone()))
        .unwrap_or(false);
    if !ok {
        panic_with_error!(e, ContractError::NotSigner);
    }
}

fn next_proposal_id(e: &Env) -> u32 {
    let id: u32 = e
        .storage()
        .instance()
        .get(&DataKey::PauseProposalCounter)
        .unwrap_or(0);
    let next = id
        .checked_add(1)
        .unwrap_or_else(|| panic_with_error!(e, ContractError::Overflow));
    e.storage()
        .instance()
        .set(&DataKey::PauseProposalCounter, &next);
    id
}

fn record_approval(e: &Env, proposal_id: u32, signer: &Address) {
    let approval_key = DataKey::PauseApproval(proposal_id, signer.clone());
    if e.storage().instance().has(&approval_key) {
        return;
    }
    e.storage().instance().set(&approval_key, &true);
    let count: u32 = e
        .storage()
        .instance()
        .get(&DataKey::PauseApprovalCount(proposal_id))
        .unwrap_or(0);
    let new_count = count
        .checked_add(1)
        .unwrap_or_else(|| panic_with_error!(e, ContractError::Overflow));
    e.storage()
        .instance()
        .set(&DataKey::PauseApprovalCount(proposal_id), &new_count);
}

pub fn pause(e: &Env, caller: &Address) -> Option<u32> {
    let threshold: u32 = e
        .storage()
        .instance()
        .get(&DataKey::PauseThreshold)
        .unwrap_or(0);
    if threshold == 0 {
        require_admin_auth(e, caller);
        do_pause(e, None, &String::from_str(e, ""));
        None
    } else {
        propose_action(e, caller, PauseAction::Pause)
    }
}

pub fn unpause(e: &Env, caller: &Address) -> Option<u32> {
    let threshold: u32 = e
        .storage()
        .instance()
        .get(&DataKey::PauseThreshold)
        .unwrap_or(0);
    if threshold == 0 {
        require_admin_auth(e, caller);
        do_unpause(e, None);
        None
    } else {
        let stored_admin: Address = e
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic_with_error!(e, ContractError::NotInitialized));
        if caller == &stored_admin {
            caller.require_auth();
            do_unpause(e, None);
            return None;
        }
        propose_action(e, caller, PauseAction::Unpause)
    }
}

fn propose_action(e: &Env, caller: &Address, action: PauseAction) -> Option<u32> {
    require_pause_signer(e, caller);
    let id = next_proposal_id(e);
    e.storage()
        .instance()
        .set(&DataKey::PauseProposal(id), &action.symbol(e));
    e.storage()
        .instance()
        .set(&DataKey::PauseApprovalCount(id), &0_u32);
    record_approval(e, id, caller);
    e.events()
        .publish((Symbol::new(e, "pause_proposed"), id), action.symbol(e));
    Some(id)
}

pub fn approve_pause_proposal(e: &Env, signer: &Address, proposal_id: u32) {
    require_pause_signer(e, signer);
    let _action: Symbol = e
        .storage()
        .instance()
        .get(&DataKey::PauseProposal(proposal_id))
        .unwrap_or_else(|| panic_with_error!(e, ContractError::ProposalNotFound));
    record_approval(e, proposal_id, signer);
    e.events().publish(
        (Symbol::new(e, "pause_approved"), proposal_id),
        signer.clone(),
    );
}

pub fn execute_pause_proposal(e: &Env, proposal_id: u32) {
    let action: Symbol = e
        .storage()
        .instance()
        .get(&DataKey::PauseProposal(proposal_id))
        .unwrap_or_else(|| panic_with_error!(e, ContractError::ProposalNotFound));
    let threshold: u32 = e
        .storage()
        .instance()
        .get(&DataKey::PauseThreshold)
        .unwrap_or(0);
    let approvals: u32 = e
        .storage()
        .instance()
        .get(&DataKey::PauseApprovalCount(proposal_id))
        .unwrap_or(0);
    if approvals < threshold {
        panic_with_error!(e, ContractError::InsufficientApprovals);
    }
    match PauseAction::from_symbol(e, action) {
        Some(PauseAction::Pause) => do_pause(e, Some(proposal_id), &String::from_str(e, "")),
        Some(PauseAction::Unpause) => do_unpause(e, Some(proposal_id)),
        None => panic_with_error!(e, ContractError::InvalidPauseAction),
    }
    e.storage()
        .instance()
        .remove(&DataKey::PauseProposal(proposal_id));
}

fn do_pause(e: &Env, proposal_id: Option<u32>, reason: &String) {
    e.storage().instance().set(&DataKey::Paused, &true);
    e.events()
        .publish((Symbol::new(e, "paused"),), (proposal_id, reason.clone()));
}

fn do_unpause(e: &Env, proposal_id: Option<u32>) {
    e.storage().instance().set(&DataKey::Paused, &false);
    e.events()
        .publish((Symbol::new(e, "unpaused"),), proposal_id);
}

pub fn get_pause_state(e: &Env) -> PauseState {
    PauseState {
        is_paused: is_paused(e),
        threshold: e
            .storage()
            .instance()
            .get(&DataKey::PauseThreshold)
            .unwrap_or(0),
        signer_count: e
            .storage()
            .instance()
            .get(&DataKey::PauseSignerCount)
            .unwrap_or(0),
    }
}

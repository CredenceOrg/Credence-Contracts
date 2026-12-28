use crate::*;
use credence_errors::ContractError;
use soroban_sdk::{Address, Env, Symbol};

mod pausable_tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;

    fn setup() -> (Env, CredenceRegistryClient<'static>, Address) {
        let e = Env::default();
        let contract_id = e.register(CredenceRegistry, ());
        let client = CredenceRegistryClient::new(&e, &contract_id);
        let admin = Address::generate(&e);
        e.mock_all_auths();
        client.initialize(&admin);
        (e, client, admin)
    }

    #[test]
    fn test_get_pause_state_defaults_after_init() {
        let (_e, client, _admin) = setup();

        let state = client.get_pause_state();

        // After initialization the contract should not be paused
        assert!(!state.is_paused);
        // No signers configured yet
        assert_eq!(state.signer_count, 0);
        // Threshold defaults to 0 (admin-direct pause)
        assert_eq!(state.threshold, 0);
    }

    #[test]
    fn test_get_pause_state_reflects_signers_and_threshold() {
        let (_e, client, admin) = setup();

        let s1 = Address::generate(&_e);
        let s2 = Address::generate(&_e);

        // Add two pause signers
        client.set_pause_signer(&admin, &s1, &true);
        let state = client.get_pause_state();
        assert!(!state.is_paused);
        assert_eq!(state.signer_count, 1);
        assert_eq!(state.threshold, 1); // auto-adjusted from 0 to 1

        client.set_pause_signer(&admin, &s2, &true);
        let state = client.get_pause_state();
        assert_eq!(state.signer_count, 2);
        assert_eq!(state.threshold, 1); // unchanged

        // Raise the threshold
        client.set_pause_threshold(&admin, &2u32);
        let state = client.get_pause_state();
        assert_eq!(state.signer_count, 2);
        assert_eq!(state.threshold, 2);
    }

    #[test]
    fn test_get_pause_state_reflects_pause_and_unpause() {
        let (_e, client, admin) = setup();

        // Direct admin pause (threshold = 0)
        client.pause(&admin);
        let state = client.get_pause_state();
        assert!(state.is_paused);

        client.unpause(&admin);
        let state = client.get_pause_state();
        assert!(!state.is_paused);
    }

    #[test]
    fn test_get_pause_state_multisig_flow() {
        let (e, client, admin) = setup();

        let s1 = Address::generate(&e);
        let s2 = Address::generate(&e);

        // Configure multisig pause
        client.set_pause_signer(&admin, &s1, &true);
        client.set_pause_signer(&admin, &s2, &true);
        client.set_pause_threshold(&admin, &2u32);

        let state = client.get_pause_state();
        assert!(!state.is_paused);
        assert_eq!(state.signer_count, 2);
        assert_eq!(state.threshold, 2);

        // Propose pause — not yet executed, so contract is still not paused
        let pid = client.pause(&s1).unwrap();
        let stored_action: Symbol = e.as_contract(&client.address, || {
            e.storage()
                .instance()
                .get(&crate::storage::DataKey::PauseProposal(pid))
                .unwrap()
        });
        assert_eq!(stored_action, Symbol::new(&e, "pause"));
        let state = client.get_pause_state();
        assert!(
            !state.is_paused,
            "contract should not be paused before threshold met"
        );

        // Second signer approves, then execute — now the contract pauses
        client.approve_pause_proposal(&s2, &pid);
        client.execute_pause_proposal(&pid);
        let state = client.get_pause_state();
        assert!(state.is_paused, "contract should be paused after execution");

        // Unpause via multisig
        let pid2 = client.unpause(&s1).unwrap();
        let state_after_proposed = client.get_pause_state();
        assert!(
            state_after_proposed.is_paused,
            "contract stays paused until unpause proposal is executed"
        );

        client.approve_pause_proposal(&s2, &pid2);
        client.execute_pause_proposal(&pid2);
        let state = client.get_pause_state();
        assert!(
            !state.is_paused,
            "contract should be unpaused after execution"
        );
    }

    #[test]
    fn invalid_pause_action_symbol_is_rejected() {
        let (e, client, admin) = setup();
        let signer = Address::generate(&e);

        client.set_pause_signer(&admin, &signer, &true);
        client.set_pause_threshold(&admin, &1_u32);
        let proposal_id = client.pause(&signer).unwrap();

        e.as_contract(&client.address, || {
            e.storage().instance().set(
                &crate::storage::DataKey::PauseProposal(proposal_id),
                &Symbol::new(&e, "invalid"),
            );
        });

        assert!(
            client.try_execute_pause_proposal(&proposal_id).is_err(),
            "unknown pause action symbols must be rejected"
        );
    }

    #[test]
    fn test_first_pause_signer_auto_sets_threshold_to_one() {
        let (e, client, admin) = setup();
        let signer = Address::generate(&e);

        client.set_pause_signer(&admin, &signer, &true);

        let state = client.get_pause_state();
        assert_eq!(state.signer_count, 1);
        assert_eq!(state.threshold, 1);
    }

    #[test]
    fn test_zero_threshold_is_rejected_while_signers_are_active() {
        let (e, client, admin) = setup();
        let signer = Address::generate(&e);

        client.set_pause_signer(&admin, &signer, &true);

        let result = client.try_set_pause_threshold(&admin, &0_u32);
        assert!(
            result.is_err(),
            "threshold must remain non-zero while signers exist"
        );
        assert_eq!(client.get_pause_state().threshold, 1);
    }

    #[test]
    fn test_remove_signer_reduces_threshold_without_overshooting() {
        let (e, client, admin) = setup();
        let s1 = Address::generate(&e);
        let s2 = Address::generate(&e);

        client.set_pause_signer(&admin, &s1, &true);
        client.set_pause_signer(&admin, &s2, &true);
        client.set_pause_threshold(&admin, &2_u32);

        client.set_pause_signer(&admin, &s2, &false);

        let state = client.get_pause_state();
        assert_eq!(state.signer_count, 1);
        assert_eq!(state.threshold, 1);
    }

    #[test]
    fn test_admin_can_recover_quickly_from_multisig_pause() {
        let (e, client, admin) = setup();
        let s1 = Address::generate(&e);
        let s2 = Address::generate(&e);

        client.set_pause_signer(&admin, &s1, &true);
        client.set_pause_signer(&admin, &s2, &true);
        client.set_pause_threshold(&admin, &2_u32);

        let proposal_id = client.pause(&s1).unwrap();
        client.approve_pause_proposal(&s2, &proposal_id);
        client.execute_pause_proposal(&proposal_id);
        assert!(client.is_paused());

        client.unpause(&admin);
        assert!(!client.is_paused());
    }

    #[test]
    fn test_pause_configuration_changes_are_rejected_while_paused() {
        let (e, client, admin) = setup();
        let signer = Address::generate(&e);

        client.pause(&admin);

        let result = client.try_set_pause_signer(&admin, &signer, &true);
        assert!(
            result.is_err(),
            "pause signer updates must be disabled while paused"
        );

        let result = client.try_set_pause_threshold(&admin, &1_u32);
        assert!(
            result.is_err(),
            "pause threshold updates must be disabled while paused"
        );
    }

    #[test]
    fn test_set_bond_code_hash_is_rejected_while_paused() {
        let (e, client, admin) = setup();

        let hash = soroban_sdk::Bytes::from_array(&e, &[7u8; 32]);
        client.set_bond_code_hash(&hash);

        client.pause(&admin);
        assert!(client.is_paused());

        // Rotation is a state mutation, so it is blocked like every other
        // admin write while the registry is paused (issue #1945).
        let rotated = soroban_sdk::Bytes::from_array(&e, &[8u8; 32]);
        let err = client
            .try_set_bond_code_hash(&rotated)
            .unwrap_err()
            .unwrap();
        assert_eq!(
            err,
            soroban_sdk::Error::from_contract_error(ContractError::ContractPaused as u32)
        );

        // Reads still work and the pinned reference survived the pause intact.
        assert_eq!(
            client.get_bond_code_hash(),
            hash,
            "a rejected rotation must leave the pinned hash unchanged"
        );

        // Recovery: the same rotation succeeds once the registry is live again.
        client.unpause(&admin);
        client.set_bond_code_hash(&rotated);
        assert_eq!(client.get_bond_code_hash(), rotated);
    }

    #[test]
    fn test_state_changes_blocked_when_paused() {
        let (_e, client, admin) = setup();

        // Pause the contract
        client.pause(&admin);
        let state = client.get_pause_state();
        assert!(state.is_paused);

        // State-changing operations should fail when paused
        let identity = Address::generate(&_e);
        let bond_contract = Address::generate(&_e);
        assert!(
            client
                .try_register(&identity, &bond_contract, &false)
                .is_err(),
            "register should fail when paused"
        );
        assert!(
            client.try_deactivate(&identity).is_err(),
            "deactivate should fail when paused"
        );

        // Read-only operations should still succeed
        assert!(!client.is_registered(&identity));
    }
}

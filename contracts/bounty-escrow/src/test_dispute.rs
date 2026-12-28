#![no_std]
#[cfg(test)]
mod test_dispute {
    use super::*;
    use soroban_sdk::testutils::{Address as _, Ledger};
    use soroban_sdk::{token, Address, Env, Error};

    #[test]
    fn verify_ruling_beneficiary_win() {
        // outcome 1 = beneficiary wins
        let result = verify_ruling(ArbitrationStatus::Resolved, 1);
        assert_eq!(result, Ok(()));
    }

    #[test]
    fn verify_ruling_depositor_win() {
        // outcome 2 = depositor wins
        let result = verify_ruling(ArbitrationStatus::Resolved, 2);
        assert_eq!(result, Ok(()));
    }

    #[test]
    fn verify_ruling_tie() {
        let result = verify_ruling(ArbitrationStatus::Tied, 0);
        assert_eq!(result, Err(DisputeError::ArbitrationTied));
    }

    #[test]
    fn verify_ruling_no_quorum() {
        let result = verify_ruling(ArbitrationStatus::NoQuorum, 0);
        assert_eq!(result, Err(DisputeError::ArbitrationNoQuorum));
    }

    #[test]
    fn verify_ruling_not_resolved_zero_outcome() {
        let result = verify_ruling(ArbitrationStatus::Resolved, 0);
        assert_eq!(result, Err(DisputeError::ArbitrationNotResolved));
    }

    #[test]
    fn verify_ruling_open_status() {
        let result = verify_ruling(ArbitrationStatus::Open, 1);
        assert_eq!(result, Err(DisputeError::ArbitrationNotResolved));
    }

    #[test]
    fn open_dispute_beneficiary_can_open() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| li.timestamp = 1_000);

        let admin = Address::generate(&env);
        let depositor = Address::generate(&env);
        let beneficiary = Address::generate(&env);

        let token_contract = env.register_stellar_asset_contract_v2(Address::generate(&env));
        let token_addr = token_contract.address();
        token::StellarAssetClient::new(&env, &token_addr).mint(&depositor, &100_000);
        let token = token::Client::new(&env, &token_addr);

        let contract_id = env.register(BountyEscrow, ());
        let client = BountyEscrowClient::new(&env, &contract_id);
        client.initialize(&admin, &token_addr);

        let id = client.lock(&depositor, &beneficiary, &1_000, &2_000);

        let arb_contract = Address::generate(&env);
        client.set_arbitration_contract(&arb_contract);

        // Beneficiary can open dispute
        client.open_dispute(&beneficiary, &id, &1);

        let escrow = client.get_escrow(&id).unwrap();
        assert_eq!(escrow.status, EscrowStatus::Disputed);
    }

    #[test]
    fn open_dispute_depositor_can_open() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| li.timestamp = 1_000);

        let admin = Address::generate(&env);
        let depositor = Address::generate(&env);
        let beneficiary = Address::generate(&env);

        let token_contract = env.register_stellar_asset_contract_v2(Address::generate(&env));
        let token_addr = token_contract.address();
        token::StellarAssetClient::new(&env, &token_addr).mint(&depositor, &100_000);
        let token = token::Client::new(&env, &token_addr);

        let contract_id = env.register(BountyEscrow, ());
        let client = BountyEscrowClient::new(&env, &contract_id);
        client.initialize(&admin, &token_addr);

        let id = client.lock(&depositor, &beneficiary, &1_000, &2_000);

        let arb_contract = Address::generate(&env);
        client.set_arbitration_contract(&arb_contract);

        // Depositor can open dispute
        client.open_dispute(&depositor, &id, &1);

        let escrow = client.get_escrow(&id).unwrap();
        assert_eq!(escrow.status, EscrowStatus::Disputed);
    }

    #[test]
    fn open_dispute_unauthorized_rejected() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| li.timestamp = 1_000);

        let admin = Address::generate(&env);
        let depositor = Address::generate(&env);
        let beneficiary = Address::generate(&env);
        let stranger = Address::generate(&env);

        let token_contract = env.register_stellar_asset_contract_v2(Address::generate(&env));
        let token_addr = token_contract.address();
        token::StellarAssetClient::new(&env, &token_addr).mint(&depositor, &100_000);
        let token = token::Client::new(&env, &token_addr);

        let contract_id = env.register(BountyEscrow, ());
        let client = BountyEscrowClient::new(&env, &contract_id);
        client.initialize(&admin, &token_addr);

        let id = client.lock(&depositor, &beneficiary, &1_000, &2_000);

        let arb_contract = Address::generate(&env);
        client.set_arbitration_contract(&arb_contract);

        // Stranger cannot open dispute
        assert_eq!(
            client.try_open_dispute(&stranger, &id, &1),
            Err(Ok(contract_error(ContractError::NotEscrowParty)))
        );
    }

    #[test]
    fn open_dispute_on_closed_escrow_rejected() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| li.timestamp = 1_000);

        let admin = Address::generate(&env);
        let depositor = Address::generate(&env);
        let beneficiary = Address::generate(&env);

        let token_contract = env.register_stellar_asset_contract_v2(Address::generate(&env));
        let token_addr = token_contract.address();
        token::StellarAssetClient::new(&env, &token_addr).mint(&depositor, &100_000);
        let token = token::Client::new(&env, &token_addr);

        let contract_id = env.register(BountyEscrow, ());
        let client = BountyEscrowClient::new(&env, &contract_id);
        client.initialize(&admin, &token_addr);

        let id = client.lock(&depositor, &beneficiary, &1_000, &2_000);
        client.release(&depositor, &id);

        let arb_contract = Address::generate(&env);
        client.set_arbitration_contract(&arb_contract);

        // Cannot open dispute on released escrow
        assert_eq!(
            client.try_open_dispute(&depositor, &id, &1),
            Err(Ok(contract_error(ContractError::EscrowNotDisputable)))
        );
    }

    #[test]
    fn open_dispute_already_disputed_rejected() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| li.timestamp = 1_000);

        let admin = Address::generate(&env);
        let depositor = Address::generate(&env);
        let beneficiary = Address::generate(&env);

        let token_contract = env.register_stellar_asset_contract_v2(Address::generate(&env));
        let token_addr = token_contract.address();
        token::StellarAssetClient::new(&env, &token_addr).mint(&depositor, &100_000);
        let token = token::Client::new(&env, &token_addr);

        let contract_id = env.register(BountyEscrow, ());
        let client = BountyEscrowClient::new(&env, &contract_id);
        client.initialize(&admin, &token_addr);

        let id = client.lock(&depositor, &beneficiary, &1_000, &2_000);
        let arb_contract = Address::generate(&env);
        client.set_arbitration_contract(&arb_contract);
        client.open_dispute(&depositor, &id, &1);

        // Cannot open dispute on already disputed escrow
        assert_eq!(
            client.try_open_dispute(&beneficiary, &id, &2),
            Err(Ok(contract_error(ContractError::EscrowAlreadyDisputed)))
        );
    }

    #[test]
    fn clear_dispute_admin_can_clear() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| li.timestamp = 1_000);

        let admin = Address::generate(&env);
        let depositor = Address::generate(&env);
        let beneficiary = Address::generate(&env);

        let token_contract = env.register_stellar_asset_contract_v2(Address::generate(&env));
        let token_addr = token_contract.address();
        token::StellarAssetClient::new(&env, &token_addr).mint(&depositor, &100_000);
        let token = token::Client::new(&env, &token_addr);

        let contract_id = env.register(BountyEscrow, ());
        let client = BountyEscrowClient::new(&env, &contract_id);
        client.initialize(&admin, &token_addr);

        let id = client.lock(&depositor, &beneficiary, &1_000, &2_000);
        let arb_contract = Address::generate(&env);
        client.set_arbitration_contract(&arb_contract);
        client.open_dispute(&depositor, &id, &1);

        // Admin can clear the disputed escrow
        client.clear_dispute(&id);

        let escrow = client.get_escrow(&id).unwrap();
        assert_eq!(escrow.status, EscrowStatus::Locked);
    }

    #[test]
    fn clear_dispute_non_admin_rejected() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| li.timestamp = 1_000);

        let admin = Address::generate(&env);
        let depositor = Address::generate(&env);
        let beneficiary = Address::generate(&env);

        let token_contract = env.register_stellar_asset_contract_v2(Address::generate(&env));
        let token_addr = token_contract.address();
        token::StellarAssetClient::new(&env, &token_addr).mint(&depositor, &100_000);
        let token = token::Client::new(&env, &token_addr);

        let contract_id = env.register(BountyEscrow, ());
        let client = BountyEscrowClient::new(&env, &contract_id);
        client.initialize(&admin, &token_addr);

        let id = client.lock(&depositor, &beneficiary, &1_000, &2_000);
        let arb_contract = Address::generate(&env);
        client.set_arbitration_contract(&arb_contract);
        client.open_dispute(&depositor, &id, &1);

        // Non-admin cannot clear dispute
        assert_eq!(
            client.try_clear_dispute(&beneficiary, &id),
            Err(Ok(contract_error(ContractError::NotAdmin)))
        );
    }
}

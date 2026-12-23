use soroban_sdk::{token::StellarAssetClient, Address, Env};

/// Registers a Stellar Asset Contract and returns its address and admin client.
pub fn register_stellar_asset<'a>(
    env: &'a Env,
    admin: &Address,
) -> (Address, StellarAssetClient<'a>) {
    let token_address = env
        .register_stellar_asset_contract_v2(admin.clone())
        .address();
    let token_admin = StellarAssetClient::new(env, &token_address);
    (token_address, token_admin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;

    #[test]
    fn registers_stellar_asset_with_admin_client() {
        let env = Env::default();
        let admin = Address::generate(&env);
        let (token_address, token_admin) = register_stellar_asset(&env, &admin);

        env.mock_all_auths();
        let recipient = Address::generate(&env);
        token_admin.mint(&recipient, &100);

        assert_eq!(token_admin.balance(&recipient), 100);
        assert_ne!(token_address, admin);
    }
}

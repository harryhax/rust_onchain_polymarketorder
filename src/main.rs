use std::{env, fs, str::FromStr, sync::Arc};

use anyhow::{anyhow, Context, Result};
use clap::{Parser, Subcommand};
use ethers::{
    contract::abigen,
    core::types::{Address, U256},
    middleware::SignerMiddleware,
    providers::{Http, Middleware, Provider},
    signers::{LocalWallet, Signer},
};
use serde::Deserialize;

abigen!(
    ExchangeContract,
    r#"[
        function isOperator(address) view returns (bool)
        function fillOrder((uint256,address,address,address,uint256,uint256,uint256,uint256,uint256,uint256,uint8,uint8,bytes) order, uint256 fillAmount) external
    ]"#
);

abigen!(
    Erc20,
    r#"[
        function approve(address spender, uint256 amount) external returns (bool)
        function allowance(address owner, address spender) external view returns (uint256)
    ]"#
);

abigen!(
    Erc1155,
    r#"[
        function setApprovalForAll(address operator, bool approved) external
        function isApprovedForAll(address account, address operator) external view returns (bool)
    ]"#
);

#[derive(Parser, Debug)]
#[command(author, version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    CheckOperator,
    ApproveUsdc {
        #[arg(long)]
        amount: String,
    },
    ApproveCtf {
        #[arg(long, default_value_t = true)]
        approved: bool,
    },
    FillOrder {
        #[arg(long)]
        order_file: String,
        #[arg(long)]
        fill_amount: String,
    },
}

#[derive(Debug, Deserialize)]
struct RawOrder {
    salt: String,
    maker: String,
    signer: String,
    taker: String,
    token_id: String,
    maker_amount: String,
    taker_amount: String,
    expiration: String,
    nonce: String,
    fee_rate_bps: String,
    side: u8,
    signature_type: u8,
    signature: String,
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv().ok();

    let cli = Cli::parse();
    let rpc_url = must_env("RPC_URL")?;
    let private_key = must_env("PRIVATE_KEY")?;
    let exchange_address = parse_addr(&must_env("EXCHANGE_ADDRESS")?)?;
    let usdc_address = parse_addr(&must_env("USDC_ADDRESS")?)?;
    let chain_id: u64 = env::var("CHAIN_ID")
        .unwrap_or_else(|_| "137".to_string())
        .parse()
        .context("invalid CHAIN_ID")?;

    let provider = Provider::<Http>::try_from(rpc_url).context("invalid RPC_URL")?;
    let wallet = private_key
        .parse::<LocalWallet>()
        .context("invalid PRIVATE_KEY")?
        .with_chain_id(chain_id);

    let client = Arc::new(SignerMiddleware::new(provider, wallet));
    let me = client.address();

    let exchange = ExchangeContract::new(exchange_address, client.clone());

    match cli.command {
        Command::CheckOperator => {
            let is_operator = exchange
                .is_operator(me)
                .call()
                .await
                .context("failed to call isOperator")?;

            println!("wallet: {me:?}");
            println!("exchange: {exchange_address:?}");
            println!("is_operator: {is_operator}");
        }
        Command::ApproveUsdc { amount } => {
            let amount = parse_u256(&amount)?;
            let usdc = Erc20::new(usdc_address, client.clone());

            let pending = usdc
                .approve(exchange_address, amount)
                .send()
                .await
                .context("approve() send failed")?;

            let receipt = pending
                .await
                .context("approve() tx dropped")?
                .ok_or_else(|| anyhow!("approve() tx not mined"))?;

            let allowance = usdc
                .allowance(me, exchange_address)
                .call()
                .await
                .context("allowance() call failed")?;

            println!("approve tx: {:?}", receipt.transaction_hash);
            println!("new allowance: {allowance}");
        }
        Command::ApproveCtf { approved } => {
            let ctf_address = parse_addr(&must_env("CTF_ADDRESS")?)?;
            let ctf = Erc1155::new(ctf_address, client.clone());

            let pending = ctf
                .set_approval_for_all(exchange_address, approved)
                .send()
                .await
                .context("setApprovalForAll() send failed")?;

            let receipt = pending
                .await
                .context("setApprovalForAll() tx dropped")?
                .ok_or_else(|| anyhow!("setApprovalForAll() tx not mined"))?;

            let state = ctf
                .is_approved_for_all(me, exchange_address)
                .call()
                .await
                .context("isApprovedForAll() call failed")?;

            println!("setApprovalForAll tx: {:?}", receipt.transaction_hash);
            println!("isApprovedForAll: {state}");
        }
        Command::FillOrder {
            order_file,
            fill_amount,
        } => {
            let is_operator = exchange
                .is_operator(me)
                .call()
                .await
                .context("failed to call isOperator")?;

            if !is_operator {
                return Err(anyhow!(
                    "wallet is not an operator on this exchange. fillOrder would revert with NotOperator"
                ));
            }

            let raw = fs::read_to_string(&order_file)
                .with_context(|| format!("failed to read {order_file}"))?;
            let raw_order: RawOrder =
                serde_json::from_str(&raw).with_context(|| format!("invalid JSON in {order_file}"))?;

            let order = exchange_contract::Order {
                salt: parse_u256(&raw_order.salt)?,
                maker: parse_addr(&raw_order.maker)?,
                signer: parse_addr(&raw_order.signer)?,
                taker: parse_addr(&raw_order.taker)?,
                token_id: parse_u256(&raw_order.token_id)?,
                maker_amount: parse_u256(&raw_order.maker_amount)?,
                taker_amount: parse_u256(&raw_order.taker_amount)?,
                expiration: parse_u256(&raw_order.expiration)?,
                nonce: parse_u256(&raw_order.nonce)?,
                fee_rate_bps: parse_u256(&raw_order.fee_rate_bps)?,
                side: raw_order.side,
                signature_type: raw_order.signature_type,
                signature: parse_bytes(&raw_order.signature)?,
            };

            let fill_amount = parse_u256(&fill_amount)?;
            let pending = exchange
                .fill_order(order, fill_amount)
                .send()
                .await
                .context("fillOrder() send failed")?;

            let receipt = pending
                .await
                .context("fillOrder() tx dropped")?
                .ok_or_else(|| anyhow!("fillOrder() tx not mined"))?;

            println!("fillOrder tx: {:?}", receipt.transaction_hash);
        }
    }

    Ok(())
}

fn must_env(name: &str) -> Result<String> {
    env::var(name).with_context(|| format!("missing env var: {name}"))
}

fn parse_addr(input: &str) -> Result<Address> {
    Address::from_str(input).with_context(|| format!("invalid address: {input}"))
}

fn parse_u256(input: &str) -> Result<U256> {
    if let Some(stripped) = input.strip_prefix("0x") {
        U256::from_str_radix(stripped, 16).with_context(|| format!("invalid hex uint: {input}"))
    } else {
        U256::from_dec_str(input).with_context(|| format!("invalid decimal uint: {input}"))
    }
}

fn parse_bytes(input: &str) -> Result<Vec<u8>> {
    let stripped = input.strip_prefix("0x").unwrap_or(input);
    hex::decode(stripped).with_context(|| format!("invalid hex bytes: {input}"))
}

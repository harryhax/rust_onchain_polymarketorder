# Polymarket Direct-RPC Fill (Rust)

This is a minimal Rust CLI for direct onchain calls to Polymarket's CTF exchange on Polygon.

No Polymarket REST endpoints are used.

Important limitation:
- The production exchange `fillOrder` and `fillOrders` are protected by `onlyOperator`.
- If your wallet is not an authorized operator on the exchange contract, transaction calls revert.
- A pure onchain "market order" is not an orderbook query. This tool fills a pre-signed maker order that you provide.

## What this can do

- Check whether your wallet is an operator.
- Approve USDC to the exchange.
- Approve CTF ERC1155 transfers to the exchange.
- Submit `fillOrder` directly through Polygon RPC.

## Setup

1. Copy env template:

```bash
cp .env.example .env
```

2. Fill `.env`:
- `RPC_URL`
- `PRIVATE_KEY`
- `EXCHANGE_ADDRESS`
- `USDC_ADDRESS`
- `CTF_ADDRESS` (required only for `approve-ctf`)

3. Build:

```bash
cargo build
```

## Usage

Check operator status:

```bash
cargo run -- check-operator
```

Approve USDC (example: 100 USDC with 6 decimals):

```bash
cargo run -- approve-usdc --amount 100000000
```

Approve CTF ERC1155:

```bash
cargo run -- approve-ctf --approved true
```

Fill order from JSON:

```bash
cargo run -- fill-order --order-file order.example.json --fill-amount 50000000
```

## Order JSON format

See `order.example.json`.

Notes:
- Amounts are raw integer units.
- `side`: `0 = BUY`, `1 = SELL`.
- `signature_type`: `0 = EOA`, `1 = POLY_PROXY`, `2 = POLY_GNOSIS_SAFE`, `3 = POLY_1271`.

## BTC Up/Down markets

For BTC up/down, set `token_id` in your order JSON to the YES or NO token id for the specific market condition you want.

This tool intentionally does not discover market metadata or fetch maker orders from APIs.

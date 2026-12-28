# ProductRegistry Contract

## Overview

The `ProductRegistry` contract manages product registration, ownership transfers, recalls, and active-status lookups on Stellar Soroban. Individual `Product` records and owner indexes are stored in persistent storage with automatic TTL extension.

## Data Structures

### ProductMetadata

```rust
pub struct ProductMetadata {
    pub name: String,
    pub description: String,
    pub manufacturer: Address,
    pub origin: String,
    pub batch_number: String,
    pub ipfs_hash: String,
    pub product_type: String,
    pub material_list: Vec<String>,
    pub production_date: u64,
    pub expiry_date: u64,
}
```

### Product

```rust
pub struct Product {
    pub id: u64,
    pub metadata: ProductMetadata,
    pub owner: Address,
    pub status: ProductStatus,
    pub created_at: u64,
    pub updated_at: u64,
}
```

### ProductStatus

```rust
pub enum ProductStatus {
    Active,
    Recalled,
    Discontinued,
}
```

## Entry Points

| Method                                     | Auth           | Description                                                |
| ------------------------------------------ | -------------- | ---------------------------------------------------------- |
| `register_product(manufacturer, metadata)` | `manufacturer` | Registers a new product and returns its sequential `u64`   |
| `transfer_product(caller, id, new_owner)`  | `caller`       | Transfers ownership of an active product                   |
| `recall_product(caller, id, reason)`       | `caller`       | Marks a product as `Recalled` (owner only)                 |
| `get_product(product_id)`                  | Read-only      | Returns the `Product` record                               |
| `is_product_active(product_id)`            | Read-only      | Returns `true` if product exists and is `Active`           |
| `get_owner(product_id)`                    | Read-only      | Returns the current owner `Address`                        |
| `get_products_by_owner(owner)`             | Read-only      | Returns all `Product` records owned by `owner`             |
| `total_products()`                         | Read-only      | Returns total registered products                          |

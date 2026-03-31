# sql-rdp

A SQL parser written in Rust using recursive descent parsing. It lexes and parses SQL `SELECT` queries into an AST.

## Features

- `SELECT` with column lists or `*`
- `FROM` with joins (`INNER`, `LEFT`, `RIGHT`, `OUTER`, `CROSS`)
- `WHERE`, `GROUP BY`, `HAVING`, `ORDER BY`, `LIMIT`, `OFFSET`
- Subqueries, aliases, aggregate functions (`COUNT`, `SUM`, `AVG`, `MIN`, `MAX`)
- `IN`, `LIKE`, `IS NULL / TRUE / FALSE`, arithmetic and comparison operators

## Usage

```rust
use sql_rdp::parse;

fn main() {
    let query = "SELECT id, name FROM users WHERE age > 18 ORDER BY name ASC LIMIT 10";
    let ast = parse(query).unwrap();
    println!("{:#?}", ast);
}
```


use sql_rdp::{Query, parse};

#[test]
fn test_select_with_multi_joins() {
    let ast = parse("SELECT a.id, b.name, c.location FROM a INNER JOIN b ON a.id = b.id LEFT JOIN c ON c.id = b.id WHERE a.active = 1 ORDER BY a.id LIMIT 10").unwrap();

    assert_eq!(
        ast,
        Query {
            projection: todo!(),
            tables: todo!(),
            condition: todo!(),
            group_by: todo!(),
            having: todo!(),
            order_by: todo!(),
            limit: todo!(),
            offset: todo!()
        }
    );
}

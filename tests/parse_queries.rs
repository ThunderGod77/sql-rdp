use sql_rdp::{
    AggFunction, Atom, BinaryComparisonOperator, BinaryOperator, ColumnList, Expression,
    FromClause, InVal, JoinClause, JoinType, Query, SelectItem, SortDirection, SortItem, Table,
    parse,
};

use pretty_assertions::assert_eq;

#[test]
fn test_basic_select() {
    let ast = parse("SELECT 1").unwrap();

    assert_eq!(
        ast,
        Query {
            projection: ColumnList::List(vec![SelectItem {
                expression: Expression::Atom(Atom::Int(1)),
                alias: None
            },]),
            tables: None,
            condition: None,
            group_by: vec![],
            having: None,
            order_by: vec![],
            limit: None,
            offset: None
        }
    );
}

#[test]
fn test_select_with_multi_joins() {
    let ast = parse(
        "SELECT a.id as key, b.name, d.location FROM a \
                JOIN b ON a.id = b.id \
                LEFT JOIN c as d ON d.id = b.id \
                WHERE a.active = 1 \
                ORDER BY a.id \
                LIMIT 10",
    )
    .unwrap();

    assert_eq!(
        ast,
        Query {
            projection: ColumnList::List(vec![
                SelectItem {
                    expression: Expression::Atom(Atom::FieldExpr {
                        schema_name: None,
                        table_name: Some("a".to_string()),
                        col_name: "id".to_string()
                    }),
                    alias: Some("key".to_string())
                },
                SelectItem {
                    expression: Expression::Atom(Atom::FieldExpr {
                        schema_name: None,
                        table_name: Some("b".to_string()),
                        col_name: "name".to_string()
                    }),
                    alias: None
                },
                SelectItem {
                    expression: Expression::Atom(Atom::FieldExpr {
                        schema_name: None,
                        table_name: Some("d".to_string()),
                        col_name: "location".to_string()
                    }),
                    alias: None
                },
            ]),
            tables: Some(FromClause {
                primary_table: Table::TableName {
                    schema_name: None,
                    table_name: "a".to_string(),
                    alias: None
                },
                joins: vec![
                    JoinClause {
                        join_type: JoinType::Inner,
                        table: Table::TableName {
                            schema_name: None,
                            table_name: "b".to_string(),
                            alias: None
                        },
                        condition: Some(Expression::BinaryOp(
                            BinaryOperator::Comparision(BinaryComparisonOperator::Equal),
                            Box::new(Expression::Atom(Atom::FieldExpr {
                                schema_name: None,
                                table_name: Some("a".to_string()),
                                col_name: "id".to_string()
                            })),
                            Box::new(Expression::Atom(Atom::FieldExpr {
                                schema_name: None,
                                table_name: Some("b".to_string()),
                                col_name: "id".to_string()
                            }))
                        ))
                    },
                    JoinClause {
                        join_type: JoinType::Left,
                        table: Table::TableName {
                            schema_name: None,
                            table_name: "c".to_string(),
                            alias: Some("d".to_string())
                        },
                        condition: Some(Expression::BinaryOp(
                            BinaryOperator::Comparision(BinaryComparisonOperator::Equal),
                            Box::new(Expression::Atom(Atom::FieldExpr {
                                schema_name: None,
                                table_name: Some("d".to_string()),
                                col_name: "id".to_string()
                            })),
                            Box::new(Expression::Atom(Atom::FieldExpr {
                                schema_name: None,
                                table_name: Some("b".to_string()),
                                col_name: "id".to_string()
                            }))
                        ))
                    }
                ]
            }),
            condition: Some(Expression::BinaryOp(
                BinaryOperator::Comparision(BinaryComparisonOperator::Equal),
                Box::new(Expression::Atom(Atom::FieldExpr {
                    schema_name: None,
                    table_name: Some("a".to_string()),
                    col_name: "active".to_string()
                })),
                Box::new(Expression::Atom(Atom::Int(1)))
            )),
            group_by: vec![],
            having: None,
            order_by: vec![SortItem {
                expr: Expression::Atom(Atom::FieldExpr {
                    schema_name: None,
                    table_name: Some("a".to_string()),
                    col_name: "id".to_string()
                }),
                direction: SortDirection::Ascending
            }],
            limit: Some(10),
            offset: None
        }
    );
}

#[test]
fn test_select_with_agg() {
    let ast =
        parse("SELECT count(*) c, product_id from schema.table group by product_id having c>1")
            .unwrap();

    assert_eq!(
        ast,
        Query {
            projection: ColumnList::List(vec![
                SelectItem {
                    expression: Expression::Atom(Atom::Agg {
                        func: AggFunction::Count,
                        val: Box::new(Expression::Atom(Atom::Wildcard))
                    }),
                    alias: Some("c".to_string())
                },
                SelectItem {
                    expression: Expression::Atom(Atom::FieldExpr {
                        schema_name: None,
                        table_name: None,
                        col_name: "product_id".to_string()
                    }),
                    alias: None
                },
            ]),
            tables: Some(FromClause {
                primary_table: Table::TableName {
                    schema_name: Some("schema".to_string()),
                    table_name: "table".to_string(),
                    alias: None
                },
                joins: vec![]
            }),
            condition: None,
            group_by: vec![Expression::Atom(Atom::FieldExpr {
                schema_name: None,
                table_name: None,
                col_name: "product_id".to_string()
            })],
            having: Some(Expression::BinaryOp(
                BinaryOperator::Comparision(BinaryComparisonOperator::GreaterThan),
                Box::new(Expression::Atom(Atom::FieldExpr {
                    schema_name: None,
                    table_name: None,
                    col_name: "c".to_string()
                })),
                Box::new(Expression::Atom(Atom::Int(1)))
            )),
            order_by: vec![],
            limit: None,
            offset: None
        }
    );
}

#[test]
fn test_select_with_subquery() {
    let ast = parse("SELECT id from table where id not in (select id from b)").unwrap();

    assert_eq!(
        ast,
        Query {
            projection: ColumnList::List(vec![SelectItem {
                expression: Expression::Atom(Atom::FieldExpr {
                    schema_name: None,
                    table_name: None,
                    col_name: "id".to_string()
                }),
                alias: None
            },]),
            tables: Some(FromClause {
                primary_table: Table::TableName {
                    schema_name: None,
                    table_name: "table".to_string(),
                    alias: None
                },
                joins: vec![]
            }),
            condition: Some(Expression::InOp {
                negated: true,
                expr: Box::new(Expression::Atom(Atom::FieldExpr {
                    schema_name: None,
                    table_name: None,
                    col_name: "id".to_string()
                })),
                in_val: InVal::Query(Box::new(Query {
                    projection: ColumnList::List(vec![SelectItem {
                        expression: Expression::Atom(Atom::FieldExpr {
                            schema_name: None,
                            table_name: None,
                            col_name: "id".to_string()
                        }),
                        alias: None
                    },]),
                    tables: Some(FromClause {
                        primary_table: Table::TableName {
                            schema_name: None,
                            table_name: "b".to_string(),
                            alias: None
                        },
                        joins: vec![]
                    }),
                    condition: None,
                    group_by: vec![],
                    having: None,
                    order_by: vec![],
                    limit: None,
                    offset: None
                }))
            }),
            group_by: vec![],
            having: None,
            order_by: vec![],
            limit: None,
            offset: None
        }
    );
}

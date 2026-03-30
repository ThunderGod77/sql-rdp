use crate::{
    ast::{
        self, AggFunction, Atom, BinaryArithmeticOperator, BinaryComparisonOperator,
        BinaryLogicalOperator, BinaryOperator, BuiltInVal, ColumnList, Expression, FromClause,
        InVal, JoinClause, Query, SelectItem, Table, UnaryArithmeticOperator, UnaryLogicalOperator,
        UnaryOperator,
    },
    lexer::{Token, TokenKind},
};
use thiserror::Error;

#[derive(Error, Debug, PartialEq)]
pub enum ParserError {
    #[error("expected token {token_name} at postition {position}")]
    UnexpectedToken { token_name: String, position: usize },

    #[error("expected token {token_name} but reached end of input")]
    EndOfInput { token_name: String },

    #[error("missing alias name at position {position}")]
    MissinAliasName { position: usize },
}

pub type ParserResult<T> = Result<T, ParserError>;

pub struct Parser {
    tokens: Vec<Token>,
    current_pos: usize,
}

// responsible for parsing projection
// all column, expression to be queried
impl Parser {
    fn parse_col_name(&mut self) -> ParserResult<ast::SelectItem> {
        let expr = self.parse_expression()?;
        if self.is_token(TokenKind::As) {
            self.next_token();

            let current_token = self
                .current_token()
                .ok_or(ParserError::MissinAliasName {
                    position: self.current_pos,
                })?
                .clone();
            if let TokenKind::Identifier(val) = current_token.kind {
                self.next_token();
                return Ok(SelectItem {
                    expression: expr,
                    alias: Some(val),
                });
            } else {
                return Err(ParserError::UnexpectedToken {
                    token_name: "col alias".to_string(),
                    position: current_token.start,
                });
            }
        }

        Ok(SelectItem {
            expression: expr,
            alias: None,
        })
    }

    fn parse_projection(&mut self) -> ParserResult<ast::ColumnList> {
        self.expect_token(TokenKind::Select, "select")?;

        if self.is_token(TokenKind::Asterisk) {
            self.next_token();
            return Ok(ColumnList::All);
        }
        let first_col = self.parse_col_name()?;
        let mut result = vec![first_col];

        while self.is_token(TokenKind::Comma) {
            self.next_token();
            let col = self.parse_col_name()?;
            result.push(col);
        }
        Ok(ColumnList::List(result))
    }
}

// used to parse table expression
impl Parser {
    fn get_join_type(&mut self) -> Option<ast::JoinType> {
        let join_type = match self.current_token().map(|t| &t.kind) {
            Some(TokenKind::Inner) => {
                self.next_token();
                ast::JoinType::Inner
            }
            Some(TokenKind::Left) => {
                self.next_token();
                ast::JoinType::Left
            }
            Some(TokenKind::Right) => {
                self.next_token();
                ast::JoinType::Right
            }
            Some(TokenKind::Outer) => {
                self.next_token();
                ast::JoinType::Outer
            }
            Some(TokenKind::Cross) => {
                self.next_token();
                ast::JoinType::Cross
            }
            _ => ast::JoinType::Inner, // Default to INNER
        };

        if self.is_token(TokenKind::Join) {
            self.next_token();
            return Some(join_type);
        }
        None
    }

    fn parse_table_name(&mut self) -> ParserResult<(Option<String>, String)> {
        let ident = self.extract_identifier()?;

        if !self.is_token(TokenKind::Period) {
            return Ok((None, ident));
        }
        // consuming the period
        self.next_token();

        let ident_2 = self.extract_identifier()?;
        Ok((Some(ident), ident_2))
    }

    fn parse_table_identifier(&mut self) -> ParserResult<ast::Table> {
        let (schema, table) = self.parse_table_name()?;

        if let Ok(alias) = self.extract_identifier() {
            return Ok(ast::Table::TableName {
                schema_name: schema,
                table_name: table,
                alias: Some(alias),
            });
        }

        if self.is_token(TokenKind::As) {
            self.next_token();

            let ident = self.extract_identifier()?;
            return Ok(ast::Table::TableName {
                schema_name: schema,
                table_name: table,
                alias: Some(ident),
            });
        }

        Ok(ast::Table::TableName {
            schema_name: schema,
            table_name: table,
            alias: None,
        })
    }

    fn parse_query_identifier(&mut self) -> ParserResult<ast::Table> {
        self.expect_token(TokenKind::LeftParen, "left paren")?;
        let query = self.parse_query()?;
        self.expect_token(TokenKind::RightParen, "right paren")?;

        if !self.is_token(TokenKind::As) {
            return Ok(ast::Table::SubQuery {
                query: Box::new(query),
                alias: None,
            });
        }

        // consuming the as
        self.next_token();

        let ident = self.extract_identifier()?;
        Ok(ast::Table::SubQuery {
            query: Box::new(query),
            alias: Some(ident),
        })
    }

    fn parse_table_ref(&mut self) -> ParserResult<ast::Table> {
        if let Some(t) = self.current_token() {
            if t.kind == TokenKind::LeftParen {
                return self.parse_query_identifier();
            } else {
                return self.parse_table_identifier();
            }
        }
        Err(ParserError::EndOfInput {
            token_name: "table name or subquery".to_string(),
        })
    }

    fn parse_table(&mut self) -> ParserResult<Option<ast::FromClause>> {
        if !self.is_token(TokenKind::From) {
            return Ok(None);
        }

        self.expect_token(TokenKind::From, "from")?;

        let primary_table = self.parse_table_ref()?;
        let mut join_tables: Vec<JoinClause> = vec![];

        while let Some(join_type) = self.get_join_type() {
            let join_table = self.parse_table_ref()?;
            if self.is_token(TokenKind::On) {
                self.expect_token(TokenKind::On, "join condition")?;
                let join_condition = self.parse_expression()?;
                join_tables.push(JoinClause {
                    join_type,
                    table: join_table,
                    condition: Some(join_condition),
                });
            } else {
                join_tables.push(JoinClause {
                    join_type,
                    table: join_table,
                    condition: None,
                });
            }
        }

        Ok(Some(FromClause {
            primary_table,
            joins: join_tables,
        }))
    }
}

impl Parser {
    fn parse_where_clause(&mut self) -> ParserResult<Option<ast::Expression>> {
        if !self.is_token(TokenKind::Where) {
            return Ok(None);
        }

        self.expect_token(TokenKind::Where, "where")?;
        let expr = self.parse_expression()?;
        Ok(Some(expr))
    }

    fn parse_group_clause(&mut self) -> ParserResult<Vec<ast::Expression>> {
        if !self.is_token(TokenKind::Group) {
            return Ok(vec![]);
        }
        self.expect_token(TokenKind::Group, "group")?;
        self.expect_token(TokenKind::By, "by")?;

        let first_expr = self.parse_expression()?;
        let mut expr_list: Vec<Expression> = vec![first_expr];

        while self.is_token(TokenKind::Comma) {
            self.next_token();
            let expr = self.parse_expression()?;
            expr_list.push(expr);
        }
        Ok(expr_list)
    }

    fn parse_having_clause(&mut self) -> ParserResult<Option<ast::Expression>> {
        if !self.is_token(TokenKind::Having) {
            return Ok(None);
        }

        self.expect_token(TokenKind::Having, "having")?;
        let expr = self.parse_expression()?;
        Ok(Some(expr))
    }

    fn parse_sort_item(&mut self) -> ParserResult<ast::SortItem> {
        let expr = self.parse_expression()?;

        if self.is_token(TokenKind::Desc) {
            self.next_token();
            return Ok(ast::SortItem {
                expr,
                direction: ast::SortDirection::Descending,
            });
        }
        if self.is_token(TokenKind::Asc) {
            self.next_token();
        }
        Ok(ast::SortItem {
            expr,
            direction: ast::SortDirection::Ascending,
        })
    }

    fn parse_order_clause(&mut self) -> ParserResult<Vec<ast::SortItem>> {
        if !self.is_token(TokenKind::Order) {
            return Ok(vec![]);
        }
        self.expect_token(TokenKind::Order, "order")?;
        self.expect_token(TokenKind::By, "by")?;

        let first_sort_item = self.parse_sort_item()?;
        let mut sort_item_list = vec![first_sort_item];

        while self.is_token(TokenKind::Comma) {
            self.next_token();
            let sort_item = self.parse_sort_item()?;
            sort_item_list.push(sort_item);
        }
        Ok(sort_item_list)
    }

    fn parse_limit_clause(&mut self) -> ParserResult<Option<usize>> {
        if !self.is_token(TokenKind::Limit) {
            return Ok(None);
        }
        self.expect_token(TokenKind::Limit, "limit")?;

        if let Some(t) = self.current_token() {
            if let TokenKind::Integer(num) = t.kind {
                self.next_token();
                return Ok(Some(num as usize));
            }
            return Err(ParserError::UnexpectedToken {
                token_name: "expected a numerical value".to_string(),
                position: t.start,
            });
        }
        Err(ParserError::EndOfInput {
            token_name: "expected a limit value".to_string(),
        })
    }

    fn parse_offset_clause(&mut self) -> ParserResult<Option<usize>> {
        if !self.is_token(TokenKind::Offset) {
            return Ok(None);
        }
        self.expect_token(TokenKind::Offset, "offset")?;

        if let Some(t) = self.current_token() {
            if let TokenKind::Integer(num) = t.kind {
                self.next_token();
                return Ok(Some(num as usize));
            }
            return Err(ParserError::UnexpectedToken {
                token_name: "expected a numerical value".to_string(),
                position: t.start,
            });
        }
        Err(ParserError::EndOfInput {
            token_name: "expected a offset value".to_string(),
        })
    }
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Parser {
            tokens,
            current_pos: 0,
        }
    }

    fn advance(&mut self) {
        self.current_pos += 1
    }

    fn next_token(&mut self) -> Option<&Token> {
        let token = self.tokens.get(self.current_pos)?;
        self.current_pos += 1;
        Some(token)
    }

    fn current_token(&self) -> Option<&Token> {
        self.tokens.get(self.current_pos)
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.current_pos + 1)
    }

    fn is_select_query(&self) -> bool {
        self.current_token()
            .is_some_and(|t| t.kind == TokenKind::Select)
    }

    fn expect_token(&mut self, expected_kind: TokenKind, expected_name: &str) -> ParserResult<()> {
        if let Some(t) = self.current_token() {
            if expected_kind == t.kind {
                self.current_pos += 1;
                return Ok(());
            }
            return Err(ParserError::UnexpectedToken {
                token_name: expected_name.to_string(),
                position: t.start,
            });
        }

        Err(ParserError::EndOfInput {
            token_name: expected_name.to_string(),
        })
    }

    fn expect_token_multi(
        &mut self,
        expected_kind: Vec<TokenKind>,
        expected_name: &str,
    ) -> ParserResult<()> {
        if let Some(t) = self.current_token() {
            if expected_kind.contains(&t.kind) {
                self.current_pos += 1;
                return Ok(());
            }
            return Err(ParserError::UnexpectedToken {
                token_name: expected_name.to_string(),
                position: t.start,
            });
        }

        Err(ParserError::EndOfInput {
            token_name: expected_name.to_string(),
        })
    }

    fn is_token(&self, expected_kind: TokenKind) -> bool {
        if let Some(t) = self.current_token() {
            if t.kind == TokenKind::Eof {
                false
            } else {
                expected_kind == t.kind
            }
        } else {
            false
        }
    }

    fn is_token_multi(&self, expected_kind: Vec<TokenKind>) -> bool {
        if let Some(t) = self.current_token() {
            if t.kind == TokenKind::Eof {
                false
            } else {
                expected_kind.contains(&t.kind)
            }
        } else {
            false
        }
    }

    fn parse_built_in_value(&mut self) -> ParserResult<ast::BuiltInVal> {
        if let Some(t) = self.current_token() {
            let expr = match t.kind {
                TokenKind::True => ast::BuiltInVal::True,
                TokenKind::False => ast::BuiltInVal::False,
                TokenKind::Null => ast::BuiltInVal::Null,

                _ => {
                    return Err(ParserError::UnexpectedToken {
                        token_name: "true, false or null".to_string(),
                        position: t.start,
                    });
                }
            };
            self.current_pos += 1;
            return Ok(expr);
        };
        Err(ParserError::EndOfInput {
            token_name: "true, false or null".to_string(),
        })
    }

    fn parse_query(&mut self) -> ParserResult<ast::Query> {
        self.next_token();
        println!("{:#?}", self.current_token());
        self.next_token();
        Ok(Query {
            projection: ColumnList::List(vec![]),
            tables: None,
            condition: None,
            group_by: None,
            having: None,
            order_by: None,
            limit: None,
            offset: None,
        })
    }

    fn parse_expression(&mut self) -> ParserResult<ast::Expression> {
        self.parse_or_expression()
    }

    fn parse_or_expression(&mut self) -> ParserResult<ast::Expression> {
        let mut left = self.parse_and_expression()?;
        while self.is_token(TokenKind::Or) {
            self.next_token();
            let right = self.parse_and_expression()?;
            left = ast::Expression::BinaryOp(
                BinaryOperator::Logic(BinaryLogicalOperator::Or),
                Box::new(left),
                Box::new(right),
            );
        }
        Ok(left)
    }

    fn parse_and_expression(&mut self) -> ParserResult<ast::Expression> {
        let mut left = self.parse_not_expression()?;
        while self.is_token(TokenKind::And) {
            self.next_token();
            let right = self.parse_not_expression()?;
            left = ast::Expression::BinaryOp(
                BinaryOperator::Logic(BinaryLogicalOperator::And),
                Box::new(left),
                Box::new(right),
            );
        }
        Ok(left)
    }

    fn parse_not_expression(&mut self) -> ParserResult<ast::Expression> {
        if self.is_token(TokenKind::Not) {
            self.next_token();
            let right_expr = self.parse_is_expression()?;
            return Ok(Expression::UnaryOp(
                UnaryOperator::Logical(UnaryLogicalOperator::Not),
                Box::new(right_expr),
            ));
        }
        self.parse_is_expression()
    }

    fn parse_is_expression(&mut self) -> ParserResult<ast::Expression> {
        let left_expr = self.parse_comparision_expression()?;
        if !self.is_token(TokenKind::Is) {
            return Ok(left_expr);
        }
        self.next_token();

        let mut negated = false;
        if self.is_token(TokenKind::Not) {
            self.next_token();
            negated = true;
        }
        let is_val = self.parse_built_in_value()?;

        Ok(ast::Expression::IsOp {
            negated,
            expr: Box::new(left_expr),
            is_val,
        })
    }
    fn parse_comparision_op(&mut self) -> Option<ast::BinaryComparisonOperator> {
        if let Some(t) = self.current_token() {
            let expr = match t.kind {
                TokenKind::Equal => BinaryComparisonOperator::Equal,
                TokenKind::NotEqual => BinaryComparisonOperator::NotEqual,
                TokenKind::GreaterThan => BinaryComparisonOperator::GreaterThan,
                TokenKind::GreaterThanOrEqual => BinaryComparisonOperator::GreaterThanOrEqual,
                TokenKind::LesserThan => BinaryComparisonOperator::LesserThan,
                TokenKind::LesserThanOrEqual => BinaryComparisonOperator::LesserThanOrEqual,
                _ => {
                    return None;
                }
            };
            self.next_token();
            return Some(expr);
        };
        None
    }

    fn parse_comparision_expression(&mut self) -> ParserResult<ast::Expression> {
        let left_expr = self.parse_in_like_expression()?;
        if let Some(op) = self.parse_comparision_op() {
            let right_expr = self.parse_in_like_expression()?;
            return Ok(Expression::BinaryOp(
                BinaryOperator::Comparision(op),
                Box::new(left_expr),
                Box::new(right_expr),
            ));
        }
        Ok(left_expr)
    }

    fn parse_in_like_expression(&mut self) -> ParserResult<ast::Expression> {
        let left_expr = self.parse_add_expr()?;
        let mut negated = false;
        if self.is_token(TokenKind::Not) {
            self.next_token();
            negated = true;
        }

        if let Some(t) = self.current_token() {
            match t.kind {
                TokenKind::Like => {
                    self.next_token();
                    let right_expr = self.parse_add_expr()?;
                    return Ok(Expression::LikeOp {
                        negated,
                        ignore_case: false,
                        expr: Box::new(left_expr),
                        like_expr: Box::new(right_expr),
                    });
                }
                TokenKind::ILike => {
                    self.next_token();
                    let right_expr = self.parse_add_expr()?;
                    return Ok(Expression::LikeOp {
                        negated,
                        ignore_case: true,
                        expr: Box::new(left_expr),
                        like_expr: Box::new(right_expr),
                    });
                }
                TokenKind::In => {
                    self.next_token();
                    self.expect_token(TokenKind::LeftParen, "left parenthesis")?;
                    if self.is_select_query() {
                        let query = self.parse_query()?;
                        self.expect_token(TokenKind::RightParen, "closing parenthesis")?;
                        return Ok(Expression::InOp {
                            negated,
                            expr: Box::new(left_expr),
                            in_val: InVal::Query(Box::new(query)),
                        });
                    } else {
                        let first_expr = self.parse_expression()?;
                        let mut expr_list = vec![first_expr];
                        while self
                            .current_token()
                            .is_some_and(|t| t.kind == TokenKind::Comma)
                        {
                            self.next_token();
                            let expr = self.parse_expression()?;
                            expr_list.push(expr);
                        }
                        self.expect_token(TokenKind::RightParen, "closing parenthesis")?;
                        return Ok(Expression::InOp {
                            negated,
                            expr: Box::new(left_expr),
                            in_val: InVal::ExprList(expr_list),
                        });
                    }
                }
                _ => return Ok(left_expr),
            }
        }

        Ok(left_expr)
    }

    fn parse_add_expr(&mut self) -> ParserResult<ast::Expression> {
        let mut left = self.parse_multi_expr()?;
        println!("{:#?}", left);

        while self.is_token_multi(vec![TokenKind::Plus, TokenKind::Minus]) {
            let op = if self.is_token(TokenKind::Plus) {
                BinaryArithmeticOperator::Addition
            } else {
                BinaryArithmeticOperator::Subtraction
            };
            self.next_token();

            let right = self.parse_multi_expr()?;

            left = ast::Expression::BinaryOp(
                BinaryOperator::Arithmetic(op),
                Box::new(left),
                Box::new(right),
            );
        }
        Ok(left)
    }

    fn parse_multi_expr(&mut self) -> ParserResult<ast::Expression> {
        let mut left = self.parse_exponent_expr()?;

        while self.is_token_multi(vec![TokenKind::Slash, TokenKind::Asterisk, TokenKind::Mod]) {
            let op = if self.is_token(TokenKind::Asterisk) {
                BinaryArithmeticOperator::Multiplication
            } else if self.is_token(TokenKind::Slash) {
                BinaryArithmeticOperator::Division
            } else {
                BinaryArithmeticOperator::Mod
            };
            self.next_token();

            let right = self.parse_exponent_expr()?;

            left = ast::Expression::BinaryOp(
                BinaryOperator::Arithmetic(op),
                Box::new(left),
                Box::new(right),
            );
        }
        Ok(left)
    }

    fn parse_exponent_expr(&mut self) -> ParserResult<ast::Expression> {
        let left_expr = self.parse_unary_expr()?;

        if self.is_token(TokenKind::Exponent) {
            self.next_token();
            let right = self.parse_exponent_expr()?;
            return Ok(Expression::BinaryOp(
                BinaryOperator::Arithmetic(BinaryArithmeticOperator::Exponentiation),
                Box::new(left_expr),
                Box::new(right),
            ));
        }
        Ok(left_expr)
    }

    fn parse_unary_expr(&mut self) -> ParserResult<ast::Expression> {
        if self.is_token_multi(vec![TokenKind::Plus, TokenKind::Minus]) {
            let op = if self.is_token(TokenKind::Plus) {
                UnaryArithmeticOperator::Positive
            } else {
                UnaryArithmeticOperator::Negative
            };
            self.next_token();
            let expr = self.parse_atom()?;

            return Ok(Expression::UnaryOp(
                UnaryOperator::Arithmetic(op),
                Box::new(expr),
            ));
        }

        self.parse_atom()
    }

    fn parse_atom(&mut self) -> ParserResult<ast::Expression> {
        let current_token = self
            .current_token()
            .ok_or(ParserError::EndOfInput {
                token_name: "atom".to_string(),
            })?
            .clone();

        match current_token.kind {
            TokenKind::Literal(val) => {
                self.next_token();
                Ok(Expression::Atom(Atom::Literal(val.clone())))
            }
            TokenKind::Integer(val) => {
                self.next_token();
                Ok(Expression::Atom(Atom::Int(val)))
            }
            TokenKind::Number(val) => {
                self.next_token();
                Ok(Expression::Atom(Atom::Float(val)))
            }
            TokenKind::True => {
                self.next_token();
                Ok(Expression::Atom(Atom::BuiltInVal(BuiltInVal::True)))
            }
            TokenKind::False => {
                self.next_token();
                Ok(Expression::Atom(Atom::BuiltInVal(BuiltInVal::False)))
            }
            TokenKind::Null => {
                self.next_token();
                Ok(Expression::Atom(Atom::BuiltInVal(BuiltInVal::Null)))
            }
            TokenKind::Identifier(_) | TokenKind::QuotedIdentifier(_) => {
                let field_ident = self.parse_field_expr()?;
                Ok(Expression::Atom(field_ident))
            }
            TokenKind::LeftParen => {
                self.next_token();
                if self.is_select_query() {
                    let query = self.parse_query()?;
                    self.expect_token(TokenKind::RightParen, "right parenthesis")?;
                    return Ok(Expression::Query(Box::new(query)));
                }
                let expr = self.parse_expression()?;
                self.expect_token(TokenKind::RightParen, "right parenthesis")?;

                Ok(expr)
            }
            TokenKind::Max
            | TokenKind::Min
            | TokenKind::Sum
            | TokenKind::Avg
            | TokenKind::Count => {
                let agg_fn = match current_token.kind {
                    TokenKind::Min => AggFunction::Min,
                    TokenKind::Max => AggFunction::Max,
                    TokenKind::Sum => AggFunction::Sum,
                    TokenKind::Avg => AggFunction::Avg,
                    TokenKind::Count => AggFunction::Count,
                    _ => {
                        unreachable!("should be a valid agg function")
                    }
                };
                // consuming the agg function
                self.next_token();

                self.expect_token(TokenKind::LeftParen, "left parenthesis")?;
                let expr = self.parse_expression()?;

                self.expect_token(TokenKind::RightParen, "right parenthesis")?;

                Ok(Expression::Atom(Atom::Agg {
                    func: agg_fn,
                    val: Box::new(expr),
                }))
            }
            _ => Err(ParserError::UnexpectedToken {
                token_name: "exprected a value".to_string(),
                position: current_token.start,
            }),
        }
    }

    fn extract_identifier(&mut self) -> ParserResult<String> {
        let token = self
            .current_token()
            .ok_or(ParserError::EndOfInput {
                token_name: "identifier".to_string(),
            })?
            .clone();
        match &token.kind {
            TokenKind::Identifier(val) => {
                self.next_token();
                Ok(val.clone())
            }
            TokenKind::QuotedIdentifier(val) => {
                self.next_token();
                Ok(val.clone())
            }
            _ => Err(ParserError::UnexpectedToken {
                token_name: "identifier".to_string(),
                position: token.start,
            }),
        }
    }

    fn parse_field_expr(&mut self) -> ParserResult<ast::Atom> {
        let ident = self.extract_identifier()?;

        if !self.is_token(TokenKind::Period) {
            return Ok(Atom::FieldExpr {
                schema_name: None,
                table_name: None,
                col_name: ident,
            });
        }
        // consuming the period
        self.next_token();

        let ident_2 = self.extract_identifier()?;
        if !self.is_token(TokenKind::Period) {
            return Ok(Atom::FieldExpr {
                schema_name: None,
                table_name: Some(ident),
                col_name: ident_2,
            });
        }

        //consuming the period
        self.next_token();

        let ident_3 = self.extract_identifier()?;

        Ok(Atom::FieldExpr {
            schema_name: Some(ident),
            table_name: Some(ident_2),
            col_name: ident_3,
        })
    }

    // fn parse_join_type(&mut self, expected_kind: TokenKind) -> ParserResult<()> {
    //     self.expect_token(vec![]TokenKind::From)?;
    //
    //     Err(ParserError::EndOfInput {
    //         token_name: expected_kind,
    //     })
    // }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ast::{JoinType, SortItem},
        lexer,
    };

    fn parse_projection(query: &str) -> ParserResult<ast::ColumnList> {
        let tokens = lexer::lex(query).unwrap();
        let mut parser = Parser::new(tokens);
        parser.parse_projection()
    }

    #[test]
    fn test_parse_projection_all_col() {
        let all_col_ast = parse_projection("SELECT * from table").unwrap();
        assert_eq!(all_col_ast, ColumnList::All);
    }

    #[test]
    fn test_parse_projection_multi_col_no_alias() {
        let col_ast = parse_projection("SELECT 1, table.col+3 from table").unwrap();
        assert_eq!(
            col_ast,
            ColumnList::List(vec![
                SelectItem {
                    expression: Expression::Atom(Atom::Int(1)),
                    alias: None
                },
                SelectItem {
                    expression: Expression::BinaryOp(
                        BinaryOperator::Arithmetic(BinaryArithmeticOperator::Addition),
                        Box::new(Expression::Atom(Atom::FieldExpr {
                            schema_name: None,
                            table_name: Some("table".to_string()),
                            col_name: "col".to_string()
                        })),
                        Box::new(Expression::Atom(Atom::Int(3)))
                    ),
                    alias: None
                },
            ])
        );
    }

    #[test]
    fn test_parse_projection_multi_col_alias() {
        let col_ast =
            parse_projection("SELECT 1 as alias_1, count(col) as alias_2 from table").unwrap();
        assert_eq!(
            col_ast,
            ColumnList::List(vec![
                SelectItem {
                    expression: Expression::Atom(Atom::Int(1)),
                    alias: Some("alias_1".to_string())
                },
                SelectItem {
                    expression: Expression::Atom(Atom::Agg {
                        func: AggFunction::Count,
                        val: Box::new(Expression::Atom(Atom::FieldExpr {
                            schema_name: None,
                            table_name: None,
                            col_name: "col".to_string()
                        })),
                    }),
                    alias: Some("alias_2".to_string())
                },
            ])
        );
    }

    fn parse_expression(query: &str) -> ParserResult<ast::Expression> {
        let tokens = lexer::lex(query).unwrap();
        let mut parser = Parser::new(tokens);
        parser.parse_expression()
    }

    #[test]
    fn test_parse_expression_true() {
        let true_ast = parse_expression("true").unwrap();
        assert_eq!(
            true_ast,
            ast::Expression::Atom(Atom::BuiltInVal(BuiltInVal::True))
        );
    }

    #[test]
    fn test_parse_expression_false() {
        let false_ast = parse_expression("false").unwrap();
        assert_eq!(
            false_ast,
            ast::Expression::Atom(Atom::BuiltInVal(BuiltInVal::False))
        );
    }
    #[test]
    fn test_parse_expression_null() {
        let null_ast = parse_expression("null").unwrap();
        assert_eq!(
            null_ast,
            ast::Expression::Atom(Atom::BuiltInVal(BuiltInVal::Null))
        );
    }
    #[test]
    fn test_parse_expression_int() {
        let int_ast = parse_expression("1").unwrap();
        assert_eq!(int_ast, ast::Expression::Atom(Atom::Int(1)));
    }

    #[test]
    fn test_parse_expression_float() {
        let float_ast = parse_expression("1.23").unwrap();
        assert_eq!(float_ast, ast::Expression::Atom(Atom::Float(1.23)));
    }

    #[test]
    fn test_parse_expression_literal() {
        let literal_ast = parse_expression("'hello \n world'").unwrap();
        assert_eq!(
            literal_ast,
            ast::Expression::Atom(Atom::Literal("hello \n world".to_string()))
        );
    }

    #[test]
    fn test_parse_expression_field_expr() {
        let field_expr_ast = parse_expression("schema.table.col").unwrap();
        assert_eq!(
            field_expr_ast,
            ast::Expression::Atom(Atom::FieldExpr {
                schema_name: Some("schema".to_string()),
                table_name: Some("table".to_string()),
                col_name: "col".to_string()
            })
        );
    }

    #[test]
    fn test_parse_expression_agg_fn() {
        let agg_expr_ast = parse_expression("max(col-3)").unwrap();
        let expected_agg_expr = Expression::BinaryOp(
            BinaryOperator::Arithmetic(BinaryArithmeticOperator::Subtraction),
            Box::new(Expression::Atom(Atom::FieldExpr {
                schema_name: None,
                table_name: None,
                col_name: "col".to_string(),
            })),
            Box::new(Expression::Atom(Atom::Int(3))),
        );
        assert_eq!(
            agg_expr_ast,
            ast::Expression::Atom(Atom::Agg {
                func: AggFunction::Max,
                val: Box::new(expected_agg_expr)
            })
        );
    }

    #[test]
    fn test_parse_expression_unary_arithmetic() {
        let negation_ast = parse_expression("-3").unwrap();

        assert_eq!(
            negation_ast,
            ast::Expression::UnaryOp(
                UnaryOperator::Arithmetic(UnaryArithmeticOperator::Negative),
                Box::new(ast::Expression::Atom(Atom::Int(3))),
            )
        );

        let positive_ast = parse_expression("+3").unwrap();

        assert_eq!(
            positive_ast,
            ast::Expression::UnaryOp(
                UnaryOperator::Arithmetic(UnaryArithmeticOperator::Positive),
                Box::new(ast::Expression::Atom(Atom::Int(3))),
            )
        );
    }

    #[test]
    fn test_parse_expression_arithmetic() {
        let addition_op_ast = parse_expression("5 + 7").unwrap();
        assert_eq!(
            addition_op_ast,
            ast::Expression::BinaryOp(
                BinaryOperator::Arithmetic(BinaryArithmeticOperator::Addition),
                Box::new(ast::Expression::Atom(Atom::Int(5))),
                Box::new(ast::Expression::Atom(Atom::Int(7))),
            )
        );

        let subtraction_op_ast = parse_expression("5 - 7").unwrap();
        assert_eq!(
            subtraction_op_ast,
            ast::Expression::BinaryOp(
                BinaryOperator::Arithmetic(BinaryArithmeticOperator::Subtraction),
                Box::new(ast::Expression::Atom(Atom::Int(5))),
                Box::new(ast::Expression::Atom(Atom::Int(7))),
            )
        );

        let multiplication_op_ast = parse_expression("5 * 7").unwrap();
        assert_eq!(
            multiplication_op_ast,
            ast::Expression::BinaryOp(
                BinaryOperator::Arithmetic(BinaryArithmeticOperator::Multiplication),
                Box::new(ast::Expression::Atom(Atom::Int(5))),
                Box::new(ast::Expression::Atom(Atom::Int(7))),
            )
        );

        let division_op_ast = parse_expression("5 / 7").unwrap();
        assert_eq!(
            division_op_ast,
            ast::Expression::BinaryOp(
                BinaryOperator::Arithmetic(BinaryArithmeticOperator::Division),
                Box::new(ast::Expression::Atom(Atom::Int(5))),
                Box::new(ast::Expression::Atom(Atom::Int(7))),
            )
        );

        let remainder_op_ast = parse_expression("5 % 7").unwrap();
        assert_eq!(
            remainder_op_ast,
            ast::Expression::BinaryOp(
                BinaryOperator::Arithmetic(BinaryArithmeticOperator::Mod),
                Box::new(ast::Expression::Atom(Atom::Int(5))),
                Box::new(ast::Expression::Atom(Atom::Int(7))),
            )
        );

        let exponentiation_op_ast = parse_expression("5 ^ 7").unwrap();
        assert_eq!(
            exponentiation_op_ast,
            ast::Expression::BinaryOp(
                BinaryOperator::Arithmetic(BinaryArithmeticOperator::Exponentiation),
                Box::new(ast::Expression::Atom(Atom::Int(5))),
                Box::new(ast::Expression::Atom(Atom::Int(7))),
            )
        );
        let addition_op_ast = parse_expression("5 + 7").unwrap();
        assert_eq!(
            addition_op_ast,
            ast::Expression::BinaryOp(
                BinaryOperator::Arithmetic(BinaryArithmeticOperator::Addition),
                Box::new(ast::Expression::Atom(Atom::Int(5))),
                Box::new(ast::Expression::Atom(Atom::Int(7))),
            )
        );
    }

    #[test]
    fn test_parse_expression_comparison() {
        let gte_op_ast = parse_expression("5 >= 7").unwrap();
        assert_eq!(
            gte_op_ast,
            ast::Expression::BinaryOp(
                BinaryOperator::Comparision(BinaryComparisonOperator::GreaterThanOrEqual),
                Box::new(ast::Expression::Atom(Atom::Int(5))),
                Box::new(ast::Expression::Atom(Atom::Int(7))),
            )
        );

        let gt_op_ast = parse_expression("5 > 7").unwrap();
        assert_eq!(
            gt_op_ast,
            ast::Expression::BinaryOp(
                BinaryOperator::Comparision(BinaryComparisonOperator::GreaterThan),
                Box::new(ast::Expression::Atom(Atom::Int(5))),
                Box::new(ast::Expression::Atom(Atom::Int(7))),
            )
        );

        let lte_op_ast = parse_expression("5 <= 7").unwrap();
        assert_eq!(
            lte_op_ast,
            ast::Expression::BinaryOp(
                BinaryOperator::Comparision(BinaryComparisonOperator::LesserThanOrEqual),
                Box::new(ast::Expression::Atom(Atom::Int(5))),
                Box::new(ast::Expression::Atom(Atom::Int(7))),
            )
        );

        let lt_op_ast = parse_expression("5 < 7").unwrap();
        assert_eq!(
            lt_op_ast,
            ast::Expression::BinaryOp(
                BinaryOperator::Comparision(BinaryComparisonOperator::LesserThan),
                Box::new(ast::Expression::Atom(Atom::Int(5))),
                Box::new(ast::Expression::Atom(Atom::Int(7))),
            )
        );

        let equal_op_ast = parse_expression("5 = 7").unwrap();
        assert_eq!(
            equal_op_ast,
            ast::Expression::BinaryOp(
                BinaryOperator::Comparision(BinaryComparisonOperator::Equal),
                Box::new(ast::Expression::Atom(Atom::Int(5))),
                Box::new(ast::Expression::Atom(Atom::Int(7))),
            )
        );

        let not_equal_op_ast = parse_expression("5 != 7").unwrap();
        assert_eq!(
            not_equal_op_ast,
            ast::Expression::BinaryOp(
                BinaryOperator::Comparision(BinaryComparisonOperator::NotEqual),
                Box::new(ast::Expression::Atom(Atom::Int(5))),
                Box::new(ast::Expression::Atom(Atom::Int(7))),
            )
        );
    }

    #[test]
    fn test_parse_expression_logical_not() {
        let not_ast = parse_expression("NOT is_active").unwrap();
        assert_eq!(
            not_ast,
            ast::Expression::UnaryOp(
                UnaryOperator::Logical(UnaryLogicalOperator::Not),
                Box::new(ast::Expression::Atom(Atom::FieldExpr {
                    schema_name: None,
                    table_name: None,
                    col_name: "is_active".to_string(),
                })),
            )
        );
    }

    #[test]
    fn test_parse_expression_is() {
        let is_not_null_ast = parse_expression("a is not null").unwrap();
        assert_eq!(
            is_not_null_ast,
            ast::Expression::IsOp {
                negated: true,
                expr: Box::new(ast::Expression::Atom(Atom::FieldExpr {
                    schema_name: None,
                    table_name: None,
                    col_name: "a".to_string(),
                })),
                is_val: BuiltInVal::Null,
            }
        );

        let is_true_ast = parse_expression("a is True").unwrap();
        assert_eq!(
            is_true_ast,
            ast::Expression::IsOp {
                negated: false,
                expr: Box::new(ast::Expression::Atom(Atom::FieldExpr {
                    schema_name: None,
                    table_name: None,
                    col_name: "a".to_string(),
                })),
                is_val: BuiltInVal::True,
            }
        );

        let is_false_ast = parse_expression("a is False").unwrap();
        assert_eq!(
            is_false_ast,
            ast::Expression::IsOp {
                negated: false,
                expr: Box::new(ast::Expression::Atom(Atom::FieldExpr {
                    schema_name: None,
                    table_name: None,
                    col_name: "a".to_string(),
                })),
                is_val: BuiltInVal::False,
            }
        )
    }

    #[test]
    fn test_parse_expression_like() {
        let like_ast = parse_expression("b like '%hello%'").unwrap();
        assert_eq!(
            like_ast,
            ast::Expression::LikeOp {
                negated: false,
                ignore_case: false,
                expr: Box::new(ast::Expression::Atom(Atom::FieldExpr {
                    schema_name: None,
                    table_name: None,
                    col_name: "b".to_string(),
                })),
                like_expr: Box::new(ast::Expression::Atom(Atom::Literal("%hello%".to_string()))),
            }
        );

        let not_ilike_ast = parse_expression("c not ilike '%Lol%'").unwrap();
        assert_eq!(
            not_ilike_ast,
            ast::Expression::LikeOp {
                negated: true,
                ignore_case: true,
                expr: Box::new(ast::Expression::Atom(Atom::FieldExpr {
                    schema_name: None,
                    table_name: None,
                    col_name: "c".to_string(),
                })),
                like_expr: Box::new(ast::Expression::Atom(Atom::Literal("%Lol%".to_string()))),
            }
        );
    }

    #[test]
    fn test_parse_expression_in() {
        let not_in_expr_list_ast = parse_expression("a not in (1, 2, 3)").unwrap();
        assert_eq!(
            not_in_expr_list_ast,
            ast::Expression::InOp {
                negated: true,
                expr: Box::new(ast::Expression::Atom(Atom::FieldExpr {
                    schema_name: None,
                    table_name: None,
                    col_name: "a".to_string(),
                })),
                in_val: InVal::ExprList(vec![
                    ast::Expression::Atom(Atom::Int(1)),
                    ast::Expression::Atom(Atom::Int(2)),
                    ast::Expression::Atom(Atom::Int(3)),
                ],)
            }
        );

        // let in_subquery = parse_expression("c in (select * from table)").unwrap();
        // assert_eq!(
        //     in_subquery,
        //     ast::Expression::InOp {
        //         negated: false,
        //
        //         expr: Box::new(ast::Expression::Atom(Atom::FieldExpr {
        //             schema_name: None,
        //             table_name: None,
        //             col_name: "c".to_string(),
        //         })),
        //
        //         in_val: InVal::Query(Box::new(Query {
        //             projection: ColumnList::All,
        //             tables: Some(FromClause {
        //                 primary_table: Table::TableName {
        //                     schema_name: None,
        //                     table_name: "table".to_string(),
        //                     alias: None
        //                 },
        //                 joins: vec![],
        //             }),
        //             condition: None,
        //             group_by: None,
        //             having: None,
        //             order_by: None,
        //             limit: None,
        //             offset: None,
        //         }))
        //     }
        // );
    }

    #[test]
    fn test_parse_expression_logical() {
        let or_ast = parse_expression("true or false or true").unwrap();
        assert_eq!(
            or_ast,
            ast::Expression::BinaryOp(
                BinaryOperator::Logic(BinaryLogicalOperator::Or),
                Box::new(ast::Expression::BinaryOp(
                    BinaryOperator::Logic(BinaryLogicalOperator::Or),
                    Box::new(ast::Expression::Atom(Atom::BuiltInVal(BuiltInVal::True))),
                    Box::new(ast::Expression::Atom(Atom::BuiltInVal(BuiltInVal::False))),
                )),
                Box::new(ast::Expression::Atom(Atom::BuiltInVal(BuiltInVal::True)))
            )
        );

        let and_ast = parse_expression("true and false and true").unwrap();
        assert_eq!(
            and_ast,
            ast::Expression::BinaryOp(
                BinaryOperator::Logic(BinaryLogicalOperator::And),
                Box::new(ast::Expression::BinaryOp(
                    BinaryOperator::Logic(BinaryLogicalOperator::And),
                    Box::new(ast::Expression::Atom(Atom::BuiltInVal(BuiltInVal::True))),
                    Box::new(ast::Expression::Atom(Atom::BuiltInVal(BuiltInVal::False))),
                )),
                Box::new(ast::Expression::Atom(Atom::BuiltInVal(BuiltInVal::True)))
            )
        );
    }

    fn parse_limit_clause(query: &str) -> ParserResult<Option<usize>> {
        let tokens = lexer::lex(query).unwrap();
        let mut parser = Parser::new(tokens);
        parser.parse_limit_clause()
    }

    fn parse_offset_clause(query: &str) -> ParserResult<Option<usize>> {
        let tokens = lexer::lex(query).unwrap();
        let mut parser = Parser::new(tokens);
        parser.parse_offset_clause()
    }

    #[test]
    fn test_parse_limit_and_offset_clause() {
        let limit_ast = parse_limit_clause("limit 20").unwrap();
        assert_eq!(limit_ast, Some(20));

        let offset_ast = parse_offset_clause("offset 20").unwrap();
        assert_eq!(offset_ast, Some(20));
    }

    fn parse_table_clause(query: &str) -> ParserResult<Option<ast::FromClause>> {
        let tokens = lexer::lex(query).unwrap();
        let mut parser = Parser::new(tokens);
        parser.parse_table()
    }

    #[test]
    fn test_parse_from_clause() {
        let table_ast = parse_table_clause(
            "from a \
                    inner join b as table_b on a.id=table_b.id \
                    left join c table_c \
                    right join d on d.id=c.id and d.sid=5 \
                    cross join e",
        )
        .unwrap();

        assert_eq!(
            table_ast,
            Some(ast::FromClause {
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
                            alias: Some("table_b".to_string())
                        },
                        condition: Some(ast::Expression::BinaryOp(
                            BinaryOperator::Comparision(BinaryComparisonOperator::Equal),
                            Box::new(ast::Expression::Atom(Atom::FieldExpr {
                                schema_name: None,
                                table_name: Some("a".to_string()),
                                col_name: "id".to_string(),
                            })),
                            Box::new(ast::Expression::Atom(Atom::FieldExpr {
                                schema_name: None,
                                table_name: Some("table_b".to_string()),
                                col_name: "id".to_string(),
                            })),
                        ))
                    },
                    JoinClause {
                        join_type: JoinType::Left,
                        table: Table::TableName {
                            schema_name: None,
                            table_name: "c".to_string(),
                            alias: Some("table_c".to_string())
                        },
                        condition: None
                    },
                    JoinClause {
                        join_type: JoinType::Right,
                        table: Table::TableName {
                            schema_name: None,
                            table_name: "d".to_string(),
                            alias: None
                        },
                        condition: Some(ast::Expression::BinaryOp(
                            BinaryOperator::Logic(BinaryLogicalOperator::And),
                            Box::new(ast::Expression::BinaryOp(
                                BinaryOperator::Comparision(BinaryComparisonOperator::Equal),
                                Box::new(ast::Expression::Atom(Atom::FieldExpr {
                                    schema_name: None,
                                    table_name: Some("d".to_string()),
                                    col_name: "id".to_string(),
                                })),
                                Box::new(ast::Expression::Atom(Atom::FieldExpr {
                                    schema_name: None,
                                    table_name: Some("c".to_string()),
                                    col_name: "id".to_string(),
                                }))
                            )),
                            Box::new(ast::Expression::BinaryOp(
                                BinaryOperator::Comparision(BinaryComparisonOperator::Equal),
                                Box::new(ast::Expression::Atom(Atom::FieldExpr {
                                    schema_name: None,
                                    table_name: Some("d".to_string()),
                                    col_name: "sid".to_string(),
                                })),
                                Box::new(ast::Expression::Atom(Atom::Int(5)))
                            )),
                        ))
                    },
                    JoinClause {
                        join_type: JoinType::Cross,
                        table: Table::TableName {
                            schema_name: None,
                            table_name: "e".to_string(),
                            alias: None,
                        },
                        condition: None
                    }
                ]
            })
        )
    }
    fn parse_where_clause(query: &str) -> ParserResult<Option<Expression>> {
        let tokens = lexer::lex(query).unwrap();
        let mut parser = Parser::new(tokens);
        parser.parse_where_clause()
    }

    #[test]
    fn test_parse_where_clause() {
        let where_ast = parse_where_clause("where 1=1").unwrap();
        assert_eq!(
            where_ast,
            Some(ast::Expression::BinaryOp(
                BinaryOperator::Comparision(BinaryComparisonOperator::Equal),
                Box::new(ast::Expression::Atom(Atom::Int(1))),
                Box::new(ast::Expression::Atom(Atom::Int(1))),
            ))
        );

        let no_where_ast = parse_offset_clause("limit 100").unwrap();
        assert_eq!(no_where_ast, None);
    }

    fn parse_group_by_clause(query: &str) -> ParserResult<Vec<Expression>> {
        let tokens = lexer::lex(query).unwrap();
        let mut parser = Parser::new(tokens);
        parser.parse_group_clause()
    }

    #[test]
    fn test_parse_group_by_clause() {
        let multi_group_by_ast = parse_group_by_clause("group by a , table.b").unwrap();
        assert_eq!(
            multi_group_by_ast,
            vec![
                ast::Expression::Atom(Atom::FieldExpr {
                    schema_name: None,
                    table_name: None,
                    col_name: "a".to_string()
                }),
                ast::Expression::Atom(Atom::FieldExpr {
                    schema_name: None,
                    table_name: Some("table".to_string()),
                    col_name: "b".to_string()
                })
            ],
        );

        let group_by_ast = parse_group_by_clause("group by c").unwrap();
        assert_eq!(
            group_by_ast,
            vec![ast::Expression::Atom(Atom::FieldExpr {
                schema_name: None,
                table_name: None,
                col_name: "c".to_string()
            }),],
        );

        let no_group_by_ast = parse_offset_clause("limit 100").unwrap();
        assert_eq!(no_group_by_ast, None);
    }

    fn parse_having_clause(query: &str) -> ParserResult<Option<Expression>> {
        let tokens = lexer::lex(query).unwrap();
        let mut parser = Parser::new(tokens);
        parser.parse_having_clause()
    }

    #[test]
    fn test_parse_having_clause() {
        let having_ast = parse_having_clause("having 1=1").unwrap();
        assert_eq!(
            having_ast,
            Some(ast::Expression::BinaryOp(
                BinaryOperator::Comparision(BinaryComparisonOperator::Equal),
                Box::new(ast::Expression::Atom(Atom::Int(1))),
                Box::new(ast::Expression::Atom(Atom::Int(1))),
            ))
        );

        let no_having_ast = parse_offset_clause("limit 100").unwrap();
        assert_eq!(no_having_ast, None);
    }

    fn parse_order_by_clause(query: &str) -> ParserResult<Vec<SortItem>> {
        let tokens = lexer::lex(query).unwrap();
        let mut parser = Parser::new(tokens);
        parser.parse_order_clause()
    }

    #[test]
    fn test_parse_order_by_clause() {
        let multi_order_ast = parse_order_by_clause("order by a asc, b desc").unwrap();
        assert_eq!(
            multi_order_ast,
            vec![
                ast::SortItem {
                    expr: ast::Expression::Atom(Atom::FieldExpr {
                        schema_name: None,
                        table_name: None,
                        col_name: "a".to_string()
                    }),
                    direction: ast::SortDirection::Ascending
                },
                ast::SortItem {
                    expr: ast::Expression::Atom(Atom::FieldExpr {
                        schema_name: None,
                        table_name: None,
                        col_name: "b".to_string()
                    }),
                    direction: ast::SortDirection::Descending
                }
            ]
        );

        let order_ast = parse_order_by_clause("order by a").unwrap();
        assert_eq!(
            order_ast,
            vec![ast::SortItem {
                expr: ast::Expression::Atom(Atom::FieldExpr {
                    schema_name: None,
                    table_name: None,
                    col_name: "a".to_string()
                }),
                direction: ast::SortDirection::Ascending
            },]
        );

        let no_order_ast = parse_offset_clause("limit 100").unwrap();
        assert_eq!(no_order_ast, None);
    }
}

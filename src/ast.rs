#[derive(Debug, PartialEq)]
pub struct SelectItem {
    pub expression: Expression,
    pub alias: Option<String>,
}

#[derive(Debug, PartialEq)]
pub enum ColumnList {
    List(Vec<SelectItem>),
    All,
}
#[derive(Debug, PartialEq)]
pub enum Table {
    SubQuery {
        query: Box<Query>,
        alias: Option<String>,
    },
    TableName {
        schema_name: Option<String>,
        table_name: String,
        alias: Option<String>,
    },
}

#[derive(Debug, PartialEq)]
pub struct Subquery {}

#[derive(Debug, PartialEq)]
pub enum JoinType {
    Inner,
    Left,
    Right,
    Outer,
    Cross,
}

#[derive(Debug, PartialEq)]
pub struct JoinClause {
    pub join_type: JoinType,
    pub table: Table,
    pub condition: Option<Expression>,
}

#[derive(Debug, PartialEq)]
pub struct FromClause {
    pub primary_table: Table,
    pub joins: Vec<JoinClause>,
}

#[derive(Debug, PartialEq)]
pub enum SortDirection {
    Ascending,
    Descending,
}

#[derive(Debug, PartialEq)]
pub struct SortItem {
    pub expr: Expression,
    pub direction: SortDirection,
}

#[derive(Debug, PartialEq)]
pub struct Query {
    pub projection: ColumnList,
    pub tables: Option<FromClause>,
    pub condition: Option<Expression>,
    pub group_by: Option<Vec<Expression>>,
    pub having: Option<Expression>,
    pub order_by: Option<Vec<SortItem>>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

#[derive(Debug, PartialEq)]
pub enum Expression {
    BinaryOp(BinaryOperator, Box<Expression>, Box<Expression>),

    UnaryOp(UnaryOperator, Box<Expression>),

    Atom(Atom),

    Query(Box<Query>),

    IsOp {
        negated: bool,
        expr: Box<Expression>,
        is_val: BuiltInVal,
    },
    InOp {
        negated: bool,
        expr: Box<Expression>,
        in_val: InVal,
    },
    LikeOp {
        negated: bool,
        ignore_case: bool,
        expr: Box<Expression>,
        like_expr: Box<Expression>,
    },
}

#[derive(Debug, PartialEq)]
pub enum InVal {
    Query(Box<Query>),
    ExprList(Vec<Expression>),
}

#[derive(Debug, PartialEq)]
pub enum BinaryOperator {
    Arithmetic(BinaryArithmeticOperator),
    Logic(BinaryLogicalOperator),
    Comparision(BinaryComparisonOperator),
}

#[derive(Debug, PartialEq)]
pub enum BinaryArithmeticOperator {
    Addition,
    Subtraction,
    Multiplication,
    Division,
    Mod,
    Exponentiation,
}

#[derive(Debug, PartialEq)]
pub enum BinaryLogicalOperator {
    Or,
    And,
}

#[derive(Debug, PartialEq)]
pub enum BinaryComparisonOperator {
    Equal,
    NotEqual,
    GreaterThan,
    LesserThan,
    GreaterThanOrEqual,
    LesserThanOrEqual,
}

#[derive(Debug, PartialEq)]
pub enum UnaryArithmeticOperator {
    Positive,
    Negative,
}

#[derive(Debug, PartialEq)]
pub enum UnaryLogicalOperator {
    Not,
}

#[derive(Debug, PartialEq)]
pub enum UnaryOperator {
    Arithmetic(UnaryArithmeticOperator),
    Logical(UnaryLogicalOperator),
}

#[derive(Debug, PartialEq)]
pub enum BuiltInVal {
    True,
    False,
    Null,
}

#[derive(Debug, PartialEq)]
pub enum AggFunction {
    Count,
    Sum,
    Avg,
    Min,
    Max,
}

#[derive(Debug, PartialEq)]
pub enum Atom {
    Literal(String),
    Int(i64),
    Float(f64),

    BuiltInVal(BuiltInVal),
    Agg {
        func: AggFunction,
        val: Box<Expression>,
    },
    FieldExpr {
        schema_name: Option<String>,
        table_name: Option<String>,
        col_name: String,
    },
}

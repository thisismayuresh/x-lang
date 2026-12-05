//! Runtime values, object shapes, and semantic operations for the X
//! language.
//!
//! This crate is VM-agnostic: it defines [`Value`], the heap object
//! shapes, and the exact arithmetic/equality/stringification rules ported
//! from the reference interpreter. The bytecode interpreter in `crate::vm`
//! drives these operations.

mod error;
mod objects;
mod ops;
mod value;

pub use error::{Location, XError};
pub use objects::{
    ArrayMethodBinding, ArrayMethodKind, ClassValue, Closure, CollectionMethodBinding, EnumDef,
    EnumMemberValue, ExceptionValue, FieldBinding, InstanceValue, IteratorState, LockHandle,
    LockMethod, MethodBinding, NamespaceValue, Native, NativeFn, NativeHost, OverloadGroup,
    PromiseState, PromiseStatus, SuperValue, ThreadHandle, ThreadMethod, ThreadOutcome,
};
pub use ops::{
    add, add_compound, await_value, compare, contains, div, div_compound, division_by_zero,
    format_float, is_class_method, is_truthy, logical_not, loose_equal, mul, mul_compound, negate,
    overflow, plus, range_repr, rem, spread_values, strict_equal, string_to_number, stringify, sub,
    sub_compound, type_error, type_of, value_type_name, values_equal,
};
pub use value::{Numeric, ObjectKey, ObjectMap, Value};

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn truthiness_matches_python() {
        assert!(!is_truthy(&Value::Undefined));
        assert!(!is_truthy(&Value::Null));
        assert!(!is_truthy(&Value::Bool(false)));
        assert!(!is_truthy(&Value::Int(0)));
        assert!(!is_truthy(&Value::Float(0.0)));
        assert!(!is_truthy(&Value::string("")));
        assert!(!is_truthy(&Value::array(vec![])));
        assert!(!is_truthy(&Value::object(ObjectMap::new())));
        assert!(is_truthy(&Value::Int(1)));
        assert!(is_truthy(&Value::string("x")));
        assert!(is_truthy(&Value::array(vec![Value::Int(0)])));
        // Python: bool(nan) is True.
        assert!(is_truthy(&Value::Float(f64::NAN)));
    }

    #[test]
    fn strict_equality_across_numeric_kinds() {
        assert!(strict_equal(&Value::Int(1), &Value::Float(1.0)));
        assert!(!strict_equal(&Value::Int(1), &Value::Bool(true)));
        assert!(!strict_equal(&Value::Null, &Value::Undefined));
        assert!(strict_equal(&Value::Null, &Value::Null));
        assert!(strict_equal(&Value::Undefined, &Value::Undefined));
    }

    #[test]
    fn loose_equality_null_undefined_and_strings() {
        assert!(loose_equal(&Value::Null, &Value::Undefined));
        assert!(!loose_equal(&Value::Null, &Value::Int(0)));
        assert!(loose_equal(&Value::Int(1), &Value::Bool(true)));
        assert!(loose_equal(&Value::Int(5), &Value::string("5")));
        assert!(!loose_equal(&Value::Int(5), &Value::string("x")));
        assert!(loose_equal(&Value::string(""), &Value::Int(0)));
    }

    #[test]
    fn switch_equality_is_type_strict() {
        assert!(!values_equal(&Value::Int(1), &Value::Float(1.0)));
        assert!(!values_equal(&Value::Int(1), &Value::Bool(true)));
        assert!(values_equal(
            &Value::array(vec![Value::Int(1)]),
            &Value::array(vec![Value::Int(1)])
        ));
        // Arrays compare deeply but by identity for `===`.
        let a = Value::array(vec![Value::Int(1)]);
        let b = Value::array(vec![Value::Int(1)]);
        assert!(values_equal(&a, &b));
        assert!(!strict_equal(&a, &b));
    }

    #[test]
    fn stringification_matches_python() {
        assert_eq!(stringify(&Value::Undefined), "undefined");
        assert_eq!(stringify(&Value::Null), "null");
        assert_eq!(stringify(&Value::Bool(true)), "true");
        assert_eq!(stringify(&Value::Int(-7)), "-7");
        assert_eq!(stringify(&Value::string("hi")), "hi");
        assert_eq!(
            stringify(&Value::array(vec![Value::Int(1), Value::string("a")])),
            "[1, a]"
        );
        let mut map = ObjectMap::new();
        map.set(ObjectKey::Str(Rc::from("k")), Value::Int(1));
        assert_eq!(stringify(&Value::object(map)), "{k: 1}");
    }

    #[test]
    fn float_formatting_matches_python_repr() {
        assert_eq!(format_float(5.0), "5.0");
        assert_eq!(format_float(-0.0), "-0.0");
        assert_eq!(format_float(0.5), "0.5");
        assert_eq!(format_float(1.0 / 3.0), "0.3333333333333333");
        assert_eq!(
            format_float(1e15),
            concat!("1", "000", "000", "000", "000", "000.0")
        );
        assert_eq!(format_float(1e16), "1e+16");
        assert_eq!(format_float(0.0001), "0.0001");
        assert_eq!(format_float(0.00001), "1e-05");
        assert_eq!(format_float(-1.5e-7), "-1.5e-07");
        assert_eq!(format_float(f64::INFINITY), "inf");
        assert_eq!(format_float(f64::NEG_INFINITY), "-inf");
        assert_eq!(format_float(f64::NAN), "nan");
    }

    #[test]
    fn type_of_follows_the_reference_table() {
        assert_eq!(type_of(&Value::Bool(true)), "boolean");
        assert_eq!(type_of(&Value::Int(1)), "number");
        assert_eq!(type_of(&Value::string("x")), "string");
        assert_eq!(type_of(&Value::array(vec![])), "Array");
        assert_eq!(type_of(&Value::Null), "object");
        assert_eq!(type_of(&Value::Undefined), "object");
        assert_eq!(type_of(&Value::Range(0, 3, 1)), "object");
    }

    #[test]
    fn arithmetic_follows_python() {
        assert_eq!(add(&Value::Int(1), &Value::Int(2)).unwrap(), Value::Int(3));
        assert_eq!(
            add(&Value::Int(1), &Value::string("x")).unwrap(),
            Value::string("1x")
        );
        assert_eq!(
            div(&Value::Int(10), &Value::Int(2)).unwrap(),
            Value::Float(5.0)
        );
        assert_eq!(
            div(&Value::Int(1), &Value::Int(3)).unwrap(),
            Value::Float(0.333_333_333_333_333_3)
        );
        assert_eq!(
            div(&Value::Int(1), &Value::Int(0)).unwrap_err().message,
            "Division by zero for '/'"
        );
        // Python modulo takes the sign of the divisor.
        assert_eq!(rem(&Value::Int(-5), &Value::Int(3)).unwrap(), Value::Int(1));
        assert_eq!(
            rem(&Value::Int(5), &Value::Int(-3)).unwrap(),
            Value::Int(-1)
        );
        assert!(add(&Value::string("a"), &Value::Int(1)).is_ok());
        assert_eq!(
            add(&Value::Bool(true), &Value::Int(1)).unwrap(),
            Value::Int(2)
        );
    }

    #[test]
    fn comparisons_refuse_mixed_types() {
        assert!(compare("<", &Value::Int(1), &Value::Int(2)).unwrap());
        assert!(compare("<", &Value::string("a"), &Value::string("b")).unwrap());
        assert_eq!(
            compare("<", &Value::Int(1), &Value::string("a"))
                .unwrap_err()
                .message,
            "Invalid operands for '<'"
        );
        // bool coerces to int: True < 2
        assert!(compare("<", &Value::Bool(true), &Value::Int(2)).unwrap());
    }

    #[test]
    fn membership_operator() {
        assert!(
            contains(
                &Value::Int(2),
                &Value::array(vec![Value::Int(1), Value::Int(2)])
            )
            .unwrap()
        );
        assert!(contains(&Value::string("ell"), &Value::string("hello")).unwrap());
        let mut map = ObjectMap::new();
        map.set(ObjectKey::Str(Rc::from("a")), Value::Int(1));
        assert!(contains(&Value::string("a"), &Value::object(map)).unwrap());
        assert!(!contains(&Value::string("b"), &Value::object(ObjectMap::new())).unwrap());
        assert!(contains(&Value::Int(5), &Value::Range(0, 10, 1)).unwrap());
        assert!(!contains(&Value::Int(10), &Value::Range(0, 10, 1)).unwrap());
    }

    #[test]
    fn array_identity_semantics() {
        let a = Value::array(vec![Value::Int(1)]);
        let b = a.clone();
        assert!(strict_equal(&a, &b));
        let Value::Array(items) = &b else {
            panic!("expected array");
        };
        items.borrow_mut().push(Value::Int(2));
        let Value::Array(items) = &a else {
            panic!("expected array");
        };
        assert_eq!(items.borrow().len(), 2);
    }

    #[test]
    fn circular_arrays_stringify_as_circular() {
        let items = Rc::new(RefCell::new(vec![Value::Int(1)]));
        items.borrow_mut().push(Value::Array(Rc::clone(&items)));
        assert_eq!(stringify(&Value::Array(items)), "[1, [Circular]]");
    }
}

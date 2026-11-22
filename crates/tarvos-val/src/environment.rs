use super::TarvosVal;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[derive(Clone)]
pub struct Environment {
    frame: Rc<RefCell<Frame>>,
}

struct Frame {
    bindings: HashMap<String, Rc<RefCell<TarvosVal>>>,
    locals: HashSet<String>,
    globals: HashSet<String>,
    nonlocals: HashSet<String>,
    parent: Option<Environment>,
    is_module: bool,
}

impl Environment {
    pub fn module() -> Self {
        Self {
            frame: Rc::new(RefCell::new(Frame {
                bindings: HashMap::new(),
                locals: HashSet::new(),
                globals: HashSet::new(),
                nonlocals: HashSet::new(),
                parent: None,
                is_module: true,
            })),
        }
    }

    pub fn function(parent: &Environment) -> Self {
        Self {
            frame: Rc::new(RefCell::new(Frame {
                bindings: HashMap::new(),
                locals: HashSet::new(),
                globals: HashSet::new(),
                nonlocals: HashSet::new(),
                parent: Some(parent.clone()),
                is_module: false,
            })),
        }
    }

    pub fn declare_global(&self, name: impl Into<String>) -> Result<(), String> {
        let name = name.into();
        let mut frame = self.frame.borrow_mut();
        if frame.is_module {
            return Ok(());
        }
        if frame.nonlocals.contains(&name) || frame.locals.contains(&name) {
            return Err(format!(
                "SyntaxError: name '{name}' is assigned before its global declaration"
            ));
        }
        frame.globals.insert(name);
        Ok(())
    }

    pub fn declare_nonlocal(&self, name: impl Into<String>) -> Result<(), String> {
        let name = name.into();
        {
            let frame = self.frame.borrow();
            if frame.is_module {
                return Err(
                    "SyntaxError: nonlocal declaration not allowed at module scope".to_string(),
                );
            }
            if frame.globals.contains(&name) || frame.locals.contains(&name) {
                return Err(format!(
                    "SyntaxError: name '{name}' is assigned before its nonlocal declaration"
                ));
            }
        }
        if self.find_nonlocal_frame(&name).is_none() {
            return Err(format!(
                "SyntaxError: no binding for nonlocal '{name}' found"
            ));
        }
        self.frame.borrow_mut().nonlocals.insert(name);
        Ok(())
    }

    pub fn define(&self, name: impl Into<String>, value: TarvosVal) -> Result<(), String> {
        let name = name.into();
        let (is_global, is_nonlocal) = {
            let frame = self.frame.borrow();
            (
                frame.globals.contains(&name),
                frame.nonlocals.contains(&name),
            )
        };
        if is_global {
            return self.root().set_local(name, value);
        }
        if is_nonlocal {
            return self
                .find_nonlocal_frame(&name)
                .ok_or_else(|| format!("NameError: nonlocal name '{name}' is not bound"))?
                .set_local(name, value);
        }
        self.frame.borrow_mut().locals.insert(name.clone());
        self.set_local(name, value)
    }

    pub fn declare_local(&self, name: impl Into<String>) -> Result<(), String> {
        let name = name.into();
        let mut frame = self.frame.borrow_mut();
        if frame.globals.contains(&name) || frame.nonlocals.contains(&name) {
            return Err(format!("SyntaxError: '{name}' is not a local name"));
        }
        frame.locals.insert(name);
        Ok(())
    }

    pub fn assign(&self, name: impl Into<String>, value: TarvosVal) -> Result<(), String> {
        self.define(name, value)
    }

    pub fn get(&self, name: &str) -> Result<TarvosVal, String> {
        let (binding, is_local, is_module) = {
            let frame = self.frame.borrow();
            (
                frame.bindings.get(name).cloned(),
                frame.locals.contains(name),
                frame.is_module,
            )
        };
        if let Some(binding) = binding {
            return Ok(binding.borrow().clone());
        }
        if is_local && !is_module {
            return Err(format!(
                "UnboundLocalError: local variable '{name}' is not associated with a value"
            ));
        }
        let parent = self.frame.borrow().parent.clone();
        match parent {
            Some(parent) => parent.get(name),
            None => Err(format!("NameError: name '{name}' is not defined")),
        }
    }

    pub fn delete(&self, name: &str) -> Result<TarvosVal, String> {
        let (is_global, is_nonlocal) = {
            let frame = self.frame.borrow();
            (frame.globals.contains(name), frame.nonlocals.contains(name))
        };
        if is_global {
            return self.root().delete_local(name);
        }
        if is_nonlocal {
            return self
                .find_nonlocal_frame(name)
                .ok_or_else(|| format!("NameError: nonlocal name '{name}' is not bound"))?
                .delete_local(name);
        }
        self.delete_local(name)
    }

    pub fn capture(&self) -> Self {
        self.clone()
    }

    fn set_local(&self, name: String, value: TarvosVal) -> Result<(), String> {
        let binding = self.frame.borrow().bindings.get(&name).cloned();
        if let Some(binding) = binding {
            *binding.borrow_mut() = value;
        } else {
            let mut frame = self.frame.borrow_mut();
            frame.locals.insert(name.clone());
            frame.bindings.insert(name, Rc::new(RefCell::new(value)));
        }
        Ok(())
    }

    fn delete_local(&self, name: &str) -> Result<TarvosVal, String> {
        let mut frame = self.frame.borrow_mut();
        match frame.bindings.remove(name) {
            Some(binding) => Ok(binding.borrow().clone()),
            None if !frame.is_module && frame.locals.contains(name) => Err(format!(
                "UnboundLocalError: local variable '{name}' is not associated with a value"
            )),
            None => Err(format!("NameError: name '{name}' is not defined")),
        }
    }

    fn root(&self) -> Environment {
        let parent = self.frame.borrow().parent.clone();
        match parent {
            Some(parent) => parent.root(),
            None => self.clone(),
        }
    }

    fn find_nonlocal_frame(&self, name: &str) -> Option<Environment> {
        let mut current = self.frame.borrow().parent.clone();
        while let Some(environment) = current {
            let frame = environment.frame.borrow();
            if !frame.is_module
                && (frame.bindings.contains_key(name) || frame.locals.contains(name))
            {
                return Some(environment.clone());
            }
            current = frame.parent.clone();
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn locals_shadow_parent_bindings_and_mutations_are_shared_with_captures() {
        let module = Environment::module();
        module
            .define("name", TarvosVal::Str("module".to_string()))
            .unwrap();
        let outer = Environment::function(&module);
        outer
            .define("name", TarvosVal::Str("outer".to_string()))
            .unwrap();
        let captured = outer.capture();
        let inner = Environment::function(&captured);
        assert_eq!(
            inner.get("name").unwrap(),
            TarvosVal::Str("outer".to_string())
        );
        outer
            .assign("name", TarvosVal::Str("changed".to_string()))
            .unwrap();
        assert_eq!(
            inner.get("name").unwrap(),
            TarvosVal::Str("changed".to_string())
        );
        inner
            .define("name", TarvosVal::Str("inner".to_string()))
            .unwrap();
        assert_eq!(
            outer.get("name").unwrap(),
            TarvosVal::Str("changed".to_string())
        );
    }

    #[test]
    fn global_and_nonlocal_assignments_update_the_declared_binding() {
        let module = Environment::module();
        module.define("count", TarvosVal::Int(1)).unwrap();
        let outer = Environment::function(&module);
        outer.define("value", TarvosVal::Int(10)).unwrap();

        let global_writer = Environment::function(&outer);
        global_writer.declare_global("count").unwrap();
        global_writer.assign("count", TarvosVal::Int(2)).unwrap();

        let nonlocal_writer = Environment::function(&outer);
        nonlocal_writer.declare_nonlocal("value").unwrap();
        nonlocal_writer.assign("value", TarvosVal::Int(11)).unwrap();

        assert_eq!(module.get("count").unwrap(), TarvosVal::Int(2));
        assert_eq!(outer.get("value").unwrap(), TarvosVal::Int(11));
    }

    #[test]
    fn global_and_nonlocal_deletion_target_the_declared_scope() {
        let module = Environment::module();
        module.define("global_value", TarvosVal::Int(1)).unwrap();
        let outer = Environment::function(&module);
        outer.define("captured", TarvosVal::Int(2)).unwrap();

        let global_deleter = Environment::function(&outer);
        global_deleter.declare_global("global_value").unwrap();
        assert_eq!(
            global_deleter.delete("global_value").unwrap(),
            TarvosVal::Int(1)
        );
        assert!(module
            .get("global_value")
            .unwrap_err()
            .starts_with("NameError:"));

        let nonlocal_deleter = Environment::function(&outer);
        nonlocal_deleter.declare_nonlocal("captured").unwrap();
        assert_eq!(
            nonlocal_deleter.delete("captured").unwrap(),
            TarvosVal::Int(2)
        );
        assert!(outer
            .get("captured")
            .unwrap_err()
            .starts_with("UnboundLocalError:"));
    }

    #[test]
    fn deletion_reports_missing_names_and_does_not_fall_through_to_parent() {
        let module = Environment::module();
        module.define("item", TarvosVal::Int(1)).unwrap();
        let local = Environment::function(&module);
        assert!(local.delete("item").unwrap_err().starts_with("NameError:"));
        local.define("item", TarvosVal::Int(2)).unwrap();
        assert_eq!(local.delete("item").unwrap(), TarvosVal::Int(2));
        assert!(local
            .get("item")
            .unwrap_err()
            .starts_with("UnboundLocalError:"));
        assert_eq!(module.get("item").unwrap(), TarvosVal::Int(1));
    }

    #[test]
    fn function_values_can_close_over_shared_environment_cells() {
        let module = Environment::module();
        let outer = Environment::function(&module);
        outer.define("value", TarvosVal::Int(10)).unwrap();
        let captured = outer.capture();
        let function = TarvosVal::Func(Rc::new(RefCell::new(move |_| {
            captured.get("value").unwrap()
        })));
        outer.assign("value", TarvosVal::Int(12)).unwrap();
        assert_eq!(function.call(Vec::new()).unwrap(), TarvosVal::Int(12));
        assert_eq!(
            TarvosVal::Int(1).call(Vec::new()).unwrap_err(),
            "TypeError: 'int' object is not callable"
        );
    }

    #[test]
    fn scope_declarations_reject_invalid_bindings() {
        let module = Environment::module();
        let function = Environment::function(&module);
        assert!(function
            .declare_nonlocal("missing")
            .unwrap_err()
            .starts_with("SyntaxError:"));
        function.define("existing", TarvosVal::None).unwrap();
        assert!(function
            .declare_global("existing")
            .unwrap_err()
            .starts_with("SyntaxError:"));
    }

    #[test]
    fn declared_but_uninitialized_locals_do_not_fall_back_to_closures() {
        let module = Environment::module();
        module.define("value", TarvosVal::Int(7)).unwrap();
        let function = Environment::function(&module);
        function.declare_local("value").unwrap();
        assert!(function
            .get("value")
            .unwrap_err()
            .starts_with("UnboundLocalError:"));
    }
}

//! A file edit capability scoped to one context-menu callback.

use std::{cell::RefCell, rc::Rc};

use mlua::{Lua, Table};

use crate::api::bind;

#[derive(Debug, Clone)]
pub struct ModTarget {
    pub name: String,
    pub files: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Replacement {
    pub from: String,
    pub to: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct FileEdit {
    pub from: String,
    pub to: String,
    pub replace: Vec<Replacement>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ModEdit {
    pub files: Vec<FileEdit>,
    pub success: String,
}

#[derive(Clone, Default)]
pub(crate) struct Scope(Rc<RefCell<Option<ModEdit>>>);

impl Scope {
    pub(crate) fn take(&self) -> Option<ModEdit> {
        self.0.borrow_mut().take()
    }

    fn submit(&self, lua: &Lua, plan: &Table, success: String) -> mlua::Result<()> {
        let current = lua.app_data_ref::<Self>();
        if !current.is_some_and(|current| Rc::ptr_eq(&current.0, &self.0)) {
            return Err(mlua::Error::runtime("edit requires the current mod action"));
        }

        if !(1..=50_000).contains(&plan.raw_len()) || self.0.borrow().is_some() {
            return Err(mlua::Error::runtime("edit expects one nonempty plan of up to 50,000 files"));
        }

        let mut files = Vec::with_capacity(plan.raw_len());
        for entry in 1..=plan.raw_len() {
            files.push(file_edit(&plan.raw_get(entry)?)?);
        }

        *self.0.borrow_mut() = Some(ModEdit { files, success });
        Ok(())
    }
}

pub(crate) fn add(lua: &Lua, module: &Table) -> mlua::Result<()> {
    let Some(scope) = lua.app_data_ref::<Scope>().map(|scope| scope.clone()) else { return Ok(()) };
    let files = lua.create_table()?;
    bind::function(lua, &files, "moon.ModFileAccess", "edit", move |lua, (plan, success): (Table, String)| {
        scope.submit(lua, &plan, success)
    })?;
    module.set("mod_files", files)
}

fn file_edit(entry: &Table) -> mlua::Result<FileEdit> {
    let from: String = entry.raw_get("from")?;
    let to = entry.raw_get::<Option<String>>("to")?.unwrap_or_else(|| from.clone());
    let mut replace = Vec::new();

    if let Some(rules) = entry.raw_get::<Option<Table>>("replace")? {
        if rules.raw_len() > 32 {
            return Err(mlua::Error::runtime("edit allows up to 32 replacements per file"));
        }

        for index in 1..=rules.raw_len() {
            let rule: Table = rules.raw_get(index)?;
            replace.push(Replacement { from: rule.raw_get("from")?, to: rule.raw_get("to")? });
        }
    }

    Ok(FileEdit { from, to, replace })
}

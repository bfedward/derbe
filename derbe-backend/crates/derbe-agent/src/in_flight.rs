//! One model call at a time per employee, so one person cannot take every slot.
//! Kept in memory: it holds per backend instance.

use std::{
    collections::BTreeSet,
    sync::{Mutex, MutexGuard, PoisonError},
};

use uuid::Uuid;

static BUSY_EMPLOYEES: Mutex<BTreeSet<Uuid>> = Mutex::new(BTreeSet::new());

/// Held while an employee's call runs. Dropping it frees them, even on error or disconnect.
pub struct EmployeeTurn(Uuid);

impl EmployeeTurn {
    /// `None` while the employee already has a call running.
    pub fn try_start(employee_unid: Uuid) -> Option<Self> {
        // Not `then_some`: building a turn that is thrown away would free the running one.
        busy().insert(employee_unid).then(|| Self(employee_unid))
    }
}

impl Drop for EmployeeTurn {
    fn drop(&mut self) {
        busy().remove(&self.0);
    }
}

/// A panic elsewhere leaves the set usable, so poisoning is ignored.
fn busy() -> MutexGuard<'static, BTreeSet<Uuid>> {
    BUSY_EMPLOYEES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::EmployeeTurn;

    #[test]
    fn allows_one_call_at_a_time_per_employee() {
        let (first, second) = (Uuid::new_v4(), Uuid::new_v4());
        let running = EmployeeTurn::try_start(first);
        assert!(running.is_some());
        assert!(EmployeeTurn::try_start(first).is_none());
        // The refused attempt must not have freed the running call.
        assert!(EmployeeTurn::try_start(first).is_none());
        assert!(EmployeeTurn::try_start(second).is_some());

        drop(running);
        assert!(EmployeeTurn::try_start(first).is_some());
    }
}

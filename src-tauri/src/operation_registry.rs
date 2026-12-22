use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc, Mutex,
    },
};

use domain::{validate_operation_id, CommandError};

const RUNNING: u8 = 0;
const CANCEL_REQUESTED: u8 = 1;
const COMMITTING: u8 = 2;
const FINISHED: u8 = 3;

#[derive(Clone, Default)]
pub struct OperationRegistry {
    inner: Arc<Mutex<BTreeMap<String, Arc<AtomicU8>>>>,
}

impl OperationRegistry {
    pub fn register_with<T, Prepare>(
        &self,
        operation_id: &str,
        prepare: Prepare,
    ) -> Result<(OperationLease, T), CommandError>
    where
        Prepare: FnOnce() -> Result<T, CommandError>,
    {
        validate_operation_id(operation_id)?;
        let mut operations = self
            .inner
            .lock()
            .map_err(|_| CommandError::internal("后台操作注册表锁已损坏"))?;
        if operations.contains_key(operation_id) {
            return Err(CommandError::new(
                "DUPLICATE_OPERATION",
                "该操作 ID 已有正在运行的后台任务",
                false,
            )
            .localized("core.command-error.duplicate-operation")
            .message_param("operationId", operation_id)
            .field("operationId"));
        }
        if !operations.is_empty() {
            return Err(
                CommandError::new("OPERATION_BUSY", "已有后台操作正在运行", true)
                    .localized("core.command-error.operation-running"),
            );
        }
        let state = Arc::new(AtomicU8::new(RUNNING));
        operations.insert(operation_id.to_owned(), state.clone());
        let lease = OperationLease {
            registry: self.clone(),
            operation_id: operation_id.to_owned(),
            state,
            released: false,
        };
        
        
        drop(operations);
        let prepared = prepare()?;
        Ok((lease, prepared))
    }

    pub fn request_cancel(&self, operation_id: &str) -> Result<bool, CommandError> {
        validate_operation_id(operation_id)?;
        let state = self
            .inner
            .lock()
            .map_err(|_| CommandError::internal("后台操作注册表锁已损坏"))?
            .get(operation_id)
            .cloned();
        let Some(state) = state else {
            return Ok(false);
        };
        let previous = state.compare_exchange(
            RUNNING,
            CANCEL_REQUESTED,
            Ordering::SeqCst,
            Ordering::SeqCst,
        );
        Ok(previous.is_ok() || previous == Err(CANCEL_REQUESTED))
    }

    pub fn with_idle<T, Action>(&self, action: Action) -> Result<T, CommandError>
    where
        Action: FnOnce() -> Result<T, CommandError>,
    {
        let operations = self
            .inner
            .lock()
            .map_err(|_| CommandError::internal("后台操作注册表锁已损坏"))?;
        if !operations.is_empty() {
            return Err(CommandError::new(
                "OPERATION_BUSY",
                "后台操作运行期间不能切换工程或部署资源",
                true,
            )
            .localized("core.command-error.operation-blocking"));
        }
        let result = action();
        drop(operations);
        result
    }

    fn unregister(&self, operation_id: &str, state: &Arc<AtomicU8>) {
        if let Ok(mut operations) = self.inner.lock() {
            if operations
                .get(operation_id)
                .is_some_and(|registered| Arc::ptr_eq(registered, state))
            {
                operations.remove(operation_id);
            }
        }
    }
}

#[derive(Clone)]
pub struct CancellationToken {
    state: Arc<AtomicU8>,
}

impl CancellationToken {
    pub fn is_canceled(&self) -> bool {
        self.state.load(Ordering::SeqCst) == CANCEL_REQUESTED
    }

    pub fn begin_commit(&self) -> bool {
        self.state
            .compare_exchange(RUNNING, COMMITTING, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }
}

pub struct OperationLease {
    registry: OperationRegistry,
    operation_id: String,
    state: Arc<AtomicU8>,
    released: bool,
}

impl OperationLease {
    pub fn cancellation_token(&self) -> CancellationToken {
        CancellationToken {
            state: self.state.clone(),
        }
    }

    pub fn finish(mut self) -> bool {
        let previous = self.state.swap(FINISHED, Ordering::SeqCst);
        self.registry.unregister(&self.operation_id, &self.state);
        self.released = true;
        previous == CANCEL_REQUESTED
    }
}

impl Drop for OperationLease {
    fn drop(&mut self) {
        if self.released {
            return;
        }
        self.state.store(FINISHED, Ordering::SeqCst);
        self.registry.unregister(&self.operation_id, &self.state);
    }
}

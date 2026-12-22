
use domain::CommandError;
use std::panic::{catch_unwind, AssertUnwindSafe};

fn failure(message: impl Into<String>) -> CommandError {
    
    CommandError::new("NATIVE_SOURCE_IO_FAILED", message, true)
}

#[cfg(windows)]
fn memory_budget() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
        return None;
    }
    let reserve = (status.ullTotalPhys / 8).max(512 * 1024 * 1024);
    Some(
        status
            .ullAvailPhys
            .min(status.ullAvailPageFile)
            .saturating_sub(reserve)
            / 2,
    )
}

#[cfg(not(windows))]
fn memory_budget() -> Option<u64> {
    None
}

#[cfg(windows)]
fn cpu_sample() -> Option<(u64, u64, u64)> {
    use windows_sys::Win32::{
        Foundation::FILETIME,
        System::Threading::{GetCurrentProcess, GetProcessTimes, GetSystemTimes},
    };
    let ticks =
        |time: FILETIME| (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    unsafe {
        let mut idle = std::mem::zeroed();
        let mut kernel = std::mem::zeroed();
        let mut user = std::mem::zeroed();
        let mut creation = std::mem::zeroed();
        let mut exit = std::mem::zeroed();
        let mut process_kernel = std::mem::zeroed();
        let mut process_user = std::mem::zeroed();
        if GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0
            || GetProcessTimes(
                GetCurrentProcess(),
                &mut creation,
                &mut exit,
                &mut process_kernel,
                &mut process_user,
            ) == 0
        {
            return None;
        }
        Some((
            ticks(kernel) + ticks(user),
            ticks(idle),
            ticks(process_kernel) + ticks(process_user),
        ))
    }
}

#[cfg(not(windows))]
fn cpu_sample() -> Option<(u64, u64, u64)> {
    None
}

fn worker_limit(
    peak_bytes: u64,
    remaining: usize,
    previous_cpu: &mut Option<(u64, u64, u64)>,
    background: bool,
) -> usize {
    let cores = std::thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(1);
    let mut cpu_limit = cores.saturating_sub(cores.div_ceil(8)).max(1);
    let current_cpu = cpu_sample();
    if let (true, Some((total, idle, own)), Some((old_total, old_idle, old_own))) =
        (background, current_cpu, *previous_cpu)
    {
        let elapsed = total.saturating_sub(old_total);
        if elapsed > 0 {
            
            let other_busy = elapsed
                .saturating_sub(idle.saturating_sub(old_idle))
                .saturating_sub(own.saturating_sub(old_own));
            let occupied = ((other_busy as f64 / elapsed as f64) * cores as f64).floor() as usize;
            cpu_limit = cpu_limit.saturating_sub(occupied).max(1);
        }
    }
    *previous_cpu = current_cpu;
    let memory_limit = match memory_budget() {
        Some(bytes) => usize::try_from(bytes.min(512 * 1024 * 1024) / peak_bytes.max(1))
            .unwrap_or(usize::MAX),
        None => 1,
    };
    
    
    
    cpu_limit.min(memory_limit).min(remaining).max(1)
}

fn lower_worker_priority() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
        };
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
    }
}

pub(crate) fn for_each<T: Sync, R: Send>(
    items: &[T],
    peak_bytes: u64,
    work: impl Fn(&T) -> Result<R, CommandError> + Sync,
    consume: impl FnMut(&T, R) -> Result<(), CommandError>,
) -> Result<(), CommandError> {
    for_each_bounded(items, peak_bytes, usize::MAX, work, consume)
}

pub(crate) fn for_each_bounded<T: Sync, R: Send>(
    items: &[T],
    peak_bytes: u64,
    maximum_workers: usize,
    work: impl Fn(&T) -> Result<R, CommandError> + Sync,
    consume: impl FnMut(&T, R) -> Result<(), CommandError>,
) -> Result<(), CommandError> {
    for_each_pipeline(items, peak_bytes, maximum_workers, 1, true, work, consume)
}

pub(crate) fn for_each_buffered<T: Sync, R: Send>(
    items: &[T],
    work_peak_bytes: u64,
    result_peak_bytes: u64,
    work: impl Fn(&T) -> Result<R, CommandError> + Sync,
    consume: impl FnMut(&T, R) -> Result<(), CommandError>,
) -> Result<(), CommandError> {
    
    
    for_each_pipeline(items, work_peak_bytes.saturating_add(result_peak_bytes.saturating_mul(4)),
        usize::MAX, 4, false, work, consume)
}

fn for_each_pipeline<T: Sync, R: Send>(
    items: &[T],
    peak_bytes: u64,
    maximum_workers: usize,
    results_per_worker: usize,
    background_priority: bool,
    work: impl Fn(&T) -> Result<R, CommandError> + Sync,
    mut consume: impl FnMut(&T, R) -> Result<(), CommandError>,
) -> Result<(), CommandError> {
    use std::sync::mpsc::{sync_channel, SyncSender};
    use std::time::{Duration, Instant};
    let mut next = 0;
    let mut spawn_limit = usize::MAX;
    let mut previous_cpu = cpu_sample();
    std::thread::scope(|scope| {
        let mut workers: Vec<SyncSender<usize>> = Vec::new();
        let (completed_sender, completed_receiver) = sync_channel(0);
        let mut handles = Vec::new();
        let mut idle = Vec::new();
        let mut completed = std::collections::BTreeMap::new();
        let mut next_consume = 0;
        let mut admission = 1;
        let mut next_sample = Instant::now();
        let result = (|| {
            while next_consume < items.len() {
                if Instant::now() >= next_sample {
                    
                    
                    
                    admission = worker_limit(peak_bytes, items.len() - next_consume, &mut previous_cpu, background_priority)
                        .min(spawn_limit).min(maximum_workers.max(1));
                    next_sample = Instant::now() + Duration::from_millis(100);
                }
                if workers.is_empty() && admission == 1 {
                    let value = catch_unwind(AssertUnwindSafe(|| work(&items[next])))
                        .unwrap_or_else(|_| Err(failure("资源转换线程异常，已中止本次操作")))?;
                    consume(&items[next], value)?;
                    next += 1;
                    next_consume += 1;
                    std::thread::yield_now();
                    continue;
                }
                while next - next_consume < admission * results_per_worker
                    && next - next_consume - completed.len() < admission && next < items.len() {
                    if idle.is_empty() && workers.len() < admission {
                        let (request, requests) = sync_channel::<usize>(0);
                        let response = completed_sender.clone();
                        let worker_id = workers.len();
                        let work = &work;
                        match std::thread::Builder::new().name("map-resource".into()).spawn_scoped(scope, move || {
                            if background_priority { lower_worker_priority(); }
                            while let Ok(index) = requests.recv() {
                                let value = catch_unwind(AssertUnwindSafe(|| work(&items[index])))
                                    .unwrap_or_else(|_| Err(failure("资源转换线程异常，已中止本次操作")));
                                if response.send((worker_id, index, value)).is_err() { break; }
                            }
                        }) {
                            Ok(handle) => {
                                idle.push(workers.len());
                                workers.push(request);
                                handles.push(handle);
                            }
                            Err(_) => {
                                spawn_limit = workers.len().max(1);
                                admission = spawn_limit;
                                break;
                            }
                        }
                    }
                    let Some(worker) = idle.pop() else { break; };
                    workers[worker].send(next).map_err(|_| failure("资源转换线程意外终止"))?;
                    next += 1;
                }
                if next > next_consume {
                    let (worker, index, value) = completed_receiver.recv().map_err(|_| failure("资源转换线程意外终止"))?;
                    completed.insert(index, value);
                    idle.push(worker);
                    while let Some(value) = completed.remove(&next_consume) {
                        consume(&items[next_consume], value?)?;
                        next_consume += 1;
                    }
                }
            }
            Ok(())
        })();
        
        
        drop(workers);
        drop(completed_receiver);
        drop(completed_sender);
        let mut worker_failed = false;
        for handle in handles {
            worker_failed |= handle.join().is_err();
        }
        result.and(if worker_failed { Err(failure("资源转换线程意外终止")) } else { Ok(()) })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, atomic::{AtomicUsize, Ordering}};
    use std::time::Duration;

    #[test]
    fn buffered_completion_keeps_order_and_bounds_live_results() {
        let live = AtomicUsize::new(0);
        let peak = AtomicUsize::new(0);
        struct ResultItem<'a> { index: usize, live: &'a AtomicUsize }
        impl Drop for ResultItem<'_> {
            fn drop(&mut self) { self.live.fetch_sub(1, Ordering::SeqCst); }
        }
        let items = (0..64).collect::<Vec<_>>();
        let mut consumed = Vec::new();
        for_each_pipeline(&items, 1024 * 1024, 2, 4, false, |&index| {
            if index % 7 == 0 { std::thread::sleep(Duration::from_millis(3)); }
            let count = live.fetch_add(1, Ordering::SeqCst) + 1;
            peak.fetch_max(count, Ordering::SeqCst);
            Ok(ResultItem { index, live: &live })
        }, |_, result| { consumed.push(result.index); Ok(()) }).unwrap();
        assert_eq!(consumed, items);
        assert_eq!(live.load(Ordering::SeqCst), 0);
        assert!(peak.load(Ordering::SeqCst) <= 8);
    }

    #[test]
    fn buffered_failures_join_outstanding_workers() {
        let active = AtomicUsize::new(0);
        struct Active<'a>(&'a AtomicUsize);
        impl Drop for Active<'_> { fn drop(&mut self) { self.0.fetch_sub(1, Ordering::SeqCst); } }
        for fail_in_work in [true, false] {
            let result = for_each_buffered(&(0..32).collect::<Vec<_>>(), 1024 * 1024, 1024, |&index| {
                active.fetch_add(1, Ordering::SeqCst);
                let _active = Active(&active);
                if index == 0 && fail_in_work { return Err(failure("work failure")); }
                std::thread::sleep(Duration::from_millis(1));
                Ok(index)
            }, |_, index| if index == 0 { Err(failure("consumer failure")) } else { Ok(()) });
            assert!(result.is_err());
            assert_eq!(active.load(Ordering::SeqCst), 0);
        }
    }

    #[test]
    fn workers_are_reused_and_results_remain_in_source_order() {
        let threads = Mutex::new(std::collections::HashSet::new());
        let items = (0..128).collect::<Vec<_>>();
        let mut consumed = Vec::new();
        for_each_bounded(&items, 1024 * 1024, 4, |&index| {
            threads.lock().unwrap().insert(std::thread::current().id());
            if index % 7 == 0 { std::thread::sleep(Duration::from_millis(1)); }
            Ok(index)
        }, |_, value| { consumed.push(value); Ok(()) }).unwrap();
        assert_eq!(consumed, items);
        
        assert!(threads.into_inner().unwrap().len() <= 5);
    }

    #[test]
    fn work_and_consumer_failures_join_all_outstanding_workers() {
        let active = AtomicUsize::new(0);
        struct Active<'a>(&'a AtomicUsize);
        impl Drop for Active<'_> { fn drop(&mut self) { self.0.fetch_sub(1, Ordering::SeqCst); } }
        for fail_in_work in [true, false] {
            let result = for_each_bounded(&(0..32).collect::<Vec<_>>(), 1024 * 1024, 4, |&index| {
                active.fetch_add(1, Ordering::SeqCst);
                let _active = Active(&active);
                if index == 0 && fail_in_work { return Err(failure("work failure")); }
                std::thread::sleep(Duration::from_millis(2));
                Ok(index)
            }, |_, index| if index == 0 { Err(failure("consumer failure")) } else { Ok(()) });
            assert!(result.is_err());
            assert_eq!(active.load(Ordering::SeqCst), 0);
        }
    }
}

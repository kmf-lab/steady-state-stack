/*
 * Copyright 2020 UT OVERSEAS INC
 *
 * Licensed under the Apache License, Version 2.0 (the "License");
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * https://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing, software
 * distributed under the License is distributed on an "AS IS" BASIS,
 * WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
 * See the License for the specific language governing permissions and
 * limitations under the License.
 */

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use crate::concurrent::logbuffer::term_reader::ErrorHandler;
use crate::concurrent::strategies::Strategy;
use crate::utils::errors::{AeronError, GenericError};

/// The trait to be implemented by agents run within AgentRunner
pub trait Agent {
    fn on_start(&mut self) -> Result<(), AeronError>;
    fn do_work(&mut self) -> Result<i32, AeronError>;
    fn on_close(&mut self) -> Result<(), AeronError>;
}

pub struct AgentStopper {
    thread: Option<thread::JoinHandle<()>>,
    tx: Sender<bool>,
}

impl AgentStopper {
    pub fn new(thread: thread::JoinHandle<()>, tx: Sender<bool>) -> Self {
        Self {
            thread: Some(thread),
            tx,
        }
    }

    pub fn stop(&mut self) {
        crate::log!(trace, "Sending stop command to AgentRunner");
        self.tx.send(true).expect("Can't send stop command to AgentRunner");

        let _b = self.thread.take().unwrap().join();

        crate::log!(trace, "AgentRunner stopped");
    }
}

pub struct AgentRunner<
    A: 'static + std::marker::Send + std::marker::Sync + Agent,
    I: 'static + std::marker::Send + std::marker::Sync + Strategy,
> {
    agent: Arc<Mutex<A>>, // need mutable Agent here as AgentRunner will change Agent state while running it
    idle_strategy: Arc<I>,
    exception_handler: Box<dyn ErrorHandler + std::marker::Send>,
    name: String,
    cpu_id: Option<usize>,
}

impl<
        A: 'static + std::marker::Send + std::marker::Sync + Agent,
        I: 'static + std::marker::Send + std::marker::Sync + Strategy,
    > AgentRunner<A, I>
{
    pub fn new(
        agent: Arc<Mutex<A>>,
        idle_strategy: Arc<I>,
        exception_handler: Box<dyn ErrorHandler + std::marker::Send>,
        name: &str,
    ) -> Self {
        Self {
            agent,
            idle_strategy,
            exception_handler,
            name: String::from(name),
            cpu_id: None,
        }
    }

    /**
     * Name given to the thread running the agent.
     *
     * @return the name given to the thread running the agent.
     */
    pub fn name(&self) -> String {
        self.name.clone()
    }

    pub fn set_name(&mut self, new_name: &str) {
        self.name = String::from(new_name);
    }

    pub fn cpu_id(&self) -> Option<usize> {
        self.cpu_id
    }

    pub fn set_cpu_id(&mut self, cpu_id: usize) {
        self.cpu_id = Some(cpu_id);
    }

    /**
     * Start the Agent running
     *
     * Will spawn a std::thread.
     * Returns closure which is once called will shutdown the runner.
     */
    pub fn start(mut this: Self) -> Result<AgentStopper, AeronError> {
        let (tx, rx) = channel::<bool>();

        let th = thread::Builder::new().name(this.name.clone()).spawn(move || {
            if let Some(id) = this.cpu_id {
                let res = core_affinity::set_for_current(core_affinity::CoreId { id });
                if !res {
                    panic!("Failed to pin thread to core {}", id);
                }
                crate::log!(trace, "AgentRunner thread started on CPU {}", id);
            } else {
                crate::log!(trace, "AgentRunner thread started");
            }
            this.run(rx);
            crate::log!(trace, "AgentRunner thread finished");
        });

        if let Ok(handle) = th {
            Ok(AgentStopper::new(handle, tx))
        } else {
            Err(GenericError::AgentStartFailed { msg: th.err() }.into())
        }
    }

    /**
     * Run the Agent duty cycle until closed
     */
    pub fn run(&mut self, stop_rx: Receiver<bool>) {
        if let Err(error) = self.agent.lock().expect("Mutex poisoned").on_start() {
            self.exception_handler.call(error);
        }

        loop {
            // Monitor message from main thread and be ready to finish the work
            if let Ok(time_to_stop) = stop_rx.try_recv() {
                if time_to_stop {
                    crate::log!(trace, "AgentRunner received stop command");
                    break;
                }
            }

            // steady_state patch: end the lock guard before idling. A guard in the `match`
            // scrutinee lives to the end of the match, so the conductor kept the mutex during
            // its idle sleep and starved every client call (add_*/find_* publication).
            let work = self.agent.lock().expect("Mutex poisoned").do_work();
            match work {
                Ok(work_cnt) => self.idle_strategy.idle_opt(work_cnt),
                Err(error) => self.exception_handler.call(error),
            }
        }

        crate::log!(trace, "AgentRunner closing");

        if let Err(error) = self.agent.lock().expect("Mutex poisoned").on_close() {
            self.exception_handler.call(error);
        }

        crate::log!(trace, "AgentRunner closed");
    }
}

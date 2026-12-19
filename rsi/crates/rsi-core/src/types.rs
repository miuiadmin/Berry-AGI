//! Shared runtime types. The event envelope is the only persisted fact shape.

use serde::{Deserialize, Serialize};

pub type Id = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorKind {
    User,
    Agent,
    Kernel,
    Adapter,
    System,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Actor {
    pub kind: ActorKind,
    pub id: String,
}

impl Actor {
    pub fn user(id: impl Into<String>) -> Self {
        Self {
            kind: ActorKind::User,
            id: id.into(),
        }
    }

    pub fn agent(id: impl Into<String>) -> Self {
        Self {
            kind: ActorKind::Agent,
            id: id.into(),
        }
    }

    pub fn kernel() -> Self {
        Self {
            kind: ActorKind::Kernel,
            id: "kernel".to_string(),
        }
    }

    pub fn adapter(id: impl Into<String>) -> Self {
        Self {
            kind: ActorKind::Adapter,
            id: id.into(),
        }
    }

    pub fn system() -> Self {
        Self {
            kind: ActorKind::System,
            id: "system".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Created,
    Planning,
    Running,
    Waiting,
    Succeeded,
    Failed,
    Cancelled,
}

impl TaskStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Planning => "planning",
            Self::Running => "running",
            Self::Waiting => "waiting",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "created" => Self::Created,
            "planning" => Self::Planning,
            "running" => Self::Running,
            "waiting" => Self::Waiting,
            "succeeded" => Self::Succeeded,
            "failed" => Self::Failed,
            "cancelled" => Self::Cancelled,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Started,
    Running,
    Waiting,
    Succeeded,
    Failed,
    Cancelled,
}

impl RunStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Started => "started",
            Self::Running => "running",
            Self::Waiting => "waiting",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "started" => Self::Started,
            "running" => Self::Running,
            "waiting" => Self::Waiting,
            "succeeded" => Self::Succeeded,
            "failed" => Self::Failed,
            "cancelled" => Self::Cancelled,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pending,
    Ready,
    Running,
    Succeeded,
    Failed,
    Skipped,
    Cancelled,
}

impl StepStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Ready => "ready",
            Self::Running => "running",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Skipped => "skipped",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "pending" => Self::Pending,
            "ready" => Self::Ready,
            "running" => Self::Running,
            "succeeded" => Self::Succeeded,
            "failed" => Self::Failed,
            "skipped" => Self::Skipped,
            "cancelled" => Self::Cancelled,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalStatus {
    Draft,
    Evaluating,
    Approved,
    Rejected,
    Applied,
    RolledBack,
}

impl ProposalStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Evaluating => "evaluating",
            Self::Approved => "approved",
            Self::Rejected => "rejected",
            Self::Applied => "applied",
            Self::RolledBack => "rolled_back",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "draft" => Self::Draft,
            "evaluating" => Self::Evaluating,
            "approved" => Self::Approved,
            "rejected" => Self::Rejected,
            "applied" => Self::Applied,
            "rolled_back" => Self::RolledBack,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventDraft {
    pub event_id: String,
    pub event_type: String,
    pub actor: Actor,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_id: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attempt_id: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step_id: Option<Id>,
    pub payload: serde_json::Value,
    pub recorded_at: String,
}

impl EventDraft {
    pub fn new(event_type: impl Into<String>, actor: Actor, payload: serde_json::Value) -> Self {
        Self {
            event_id: uuid::Uuid::now_v7().to_string(),
            event_type: event_type.into(),
            actor,
            task_id: None,
            run_id: None,
            attempt_id: None,
            step_id: None,
            payload,
            recorded_at: chrono::Utc::now().to_rfc3339(),
        }
    }

    pub fn with_task(mut self, id: impl Into<String>) -> Self {
        self.task_id = Some(id.into());
        self
    }

    pub fn with_run(mut self, id: impl Into<String>) -> Self {
        self.run_id = Some(id.into());
        self
    }

    pub fn with_attempt(mut self, id: impl Into<String>) -> Self {
        self.attempt_id = Some(id.into());
        self
    }

    pub fn with_step(mut self, id: impl Into<String>) -> Self {
        self.step_id = Some(id.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub seq: u64,
    pub event_id: String,
    pub event_type: String,
    pub actor: Actor,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_id: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub attempt_id: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step_id: Option<Id>,
    pub payload: serde_json::Value,
    pub prev_hash: String,
    pub hash: String,
    pub recorded_at: String,
}

impl Event {
    pub fn draft(&self) -> EventDraft {
        EventDraft {
            event_id: self.event_id.clone(),
            event_type: self.event_type.clone(),
            actor: self.actor.clone(),
            task_id: self.task_id.clone(),
            run_id: self.run_id.clone(),
            attempt_id: self.attempt_id.clone(),
            step_id: self.step_id.clone(),
            payload: self.payload.clone(),
            recorded_at: self.recorded_at.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "status", rename_all = "snake_case")]
pub enum EntityStatus {
    Task(TaskStatus),
    Run(RunStatus),
    Step(StepStatus),
    Proposal(ProposalStatus),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    CreateTask {
        task_id: Id,
        goal: String,
        parent_id: Option<Id>,
    },
    TransitionTask {
        task_id: Id,
        to: TaskStatus,
        reason: Option<String>,
    },
    CreateRun {
        run_id: Id,
        task_id: Id,
    },
    TransitionRun {
        run_id: Id,
        to: RunStatus,
        reason: Option<String>,
    },
    CreateStep {
        step_id: Id,
        run_id: Id,
        kind: String,
    },
    TransitionStep {
        step_id: Id,
        to: StepStatus,
        reason: Option<String>,
    },
    CreateProposal {
        proposal_id: Id,
    },
    TransitionProposal {
        proposal_id: Id,
        to: ProposalStatus,
        reason: Option<String>,
    },
}

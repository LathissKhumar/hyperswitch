CREATE TABLE alert_action (
    id               VARCHAR(64) PRIMARY KEY,
    rule_id          VARCHAR(64) NOT NULL,
    action_type      VARCHAR(32) NOT NULL,
    config           JSONB       NOT NULL,
    status           VARCHAR(32) NOT NULL,
    priority         INT         NOT NULL,
    created_by       VARCHAR(64) NOT NULL,
    last_modified_by VARCHAR(64) NOT NULL,
    created_at       TIMESTAMP   NOT NULL,
    last_modified_at TIMESTAMP   NOT NULL
);

CREATE INDEX alert_action_rule_priority_idx ON alert_action (rule_id, priority) WHERE status = 'active';

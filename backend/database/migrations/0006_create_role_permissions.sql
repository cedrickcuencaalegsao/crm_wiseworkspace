CREATE TABLE role_permissions (
  -- Role that receives the permission.
  -- Definition: UUID, required, references roles(id), deleted together with the parent row.
  role_id       UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,

  -- Permission granted to the role.
  -- Definition: UUID, required, references permissions(id), deleted together with the parent row.
  permission_id UUID NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
  PRIMARY KEY (role_id, permission_id)
);
CREATE INDEX idx_role_permissions_permission ON role_permissions (permission_id);
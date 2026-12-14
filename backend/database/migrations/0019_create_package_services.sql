CREATE TABLE package_services (
  -- Package that includes the service.
  -- Definition: UUID, required, references packages(id), deleted together with the parent row.
  package_id UUID NOT NULL REFERENCES packages(id) ON DELETE CASCADE,

  -- Service included in the package.
  -- Definition: UUID, required, references services(id).
  service_id UUID NOT NULL REFERENCES services(id),

  -- How many times the service is included.
  -- Definition: INT, required, default 1, must satisfy quantity > 0.
  quantity   INT NOT NULL DEFAULT 1 CHECK (quantity > 0),
  PRIMARY KEY (package_id, service_id)
);
CREATE INDEX idx_package_services_service ON package_services (service_id);
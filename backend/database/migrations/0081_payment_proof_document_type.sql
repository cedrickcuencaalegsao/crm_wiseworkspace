-- Payment proof document type for client portal manual payments (PayPal, bank
-- transfer, GCash, Maya). Clients upload a receipt or screenshot from the
-- payments page; staff review it like any other portal document. Uploading a
-- proof never marks an invoice as paid.
--
-- Definition: document_types row, code 'payment_proof', name 'Payment Proof'.
INSERT INTO document_types (code, name, requires_expiry, is_sensitive, is_active)
VALUES ('payment_proof', 'Payment Proof', FALSE, TRUE, TRUE)
ON CONFLICT (code) DO NOTHING;

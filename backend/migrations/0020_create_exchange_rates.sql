CREATE TABLE exchange_rates (
  -- Unique ID of the row, generated automatically.
  -- Definition: UUID, required, primary key, default gen_random_uuid().
  id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),

  -- Currency being converted from.
  -- Definition: CHAR(3), required.
  base_currency  CHAR(3) NOT NULL,

  -- Currency being converted to.
  -- Definition: CHAR(3), required.
  quote_currency CHAR(3) NOT NULL,

  -- How many units of the quote currency one unit of the base currency equals.
  -- Definition: NUMERIC(18,8), required, must satisfy rate > 0.
  rate           NUMERIC(18,8) NOT NULL CHECK (rate > 0),

  -- Moment the rate was valid. Rates are recorded when used, never assumed.
  -- Definition: TIMESTAMPTZ, required.
  as_of          TIMESTAMPTZ NOT NULL,

  -- Where the rate came from (provider or manual entry).
  -- Definition: TEXT, optional.
  source         TEXT,
  UNIQUE (base_currency, quote_currency, as_of)
);
CREATE INDEX idx_exchange_rates_pair ON exchange_rates (base_currency, quote_currency, as_of DESC);
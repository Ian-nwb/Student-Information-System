-- The Senior High strands the school offers.
ALTER TABLE settings ADD COLUMN strands TEXT[] NOT NULL DEFAULT '{STEM,ABM,HUMSS,GAS,TVL}'
    CHECK (cardinality(strands) > 0 AND strands <@ '{STEM,ABM,HUMSS,GAS,TVL}');

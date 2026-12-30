use btmeister::defs::{self, BuildToolDefs};
use btmeister::{Filter, Result};

use crate::cli;

pub fn construct(opts: cli::DefOpts) -> Result<BuildToolDefs> {
    let mut defs = defs::construct(opts.definition, opts.append_defs)?;
    if opts.lock_files {
        defs = defs.include_lock_files();
    }
    let filter = opts.filter.build_filter()?;
    for name in defs.unknown_names(&filter) {
        log::warn!("{name}: no definitions have this name, given to the filter option");
    }
    if let Filter::Includes(names) | Filter::IncludeFiles(names) = &filter {
        if names.is_empty() {
            log::warn!("no names are given to the filter option, so nothing is reported");
        }
    }
    if filter == Filter::None {
        Ok(defs)
    } else {
        Ok(defs.filter(filter))
    }
}

impl cli::FilterOpts {
    fn build_filter(self) -> Result<Filter> {
        match (
            self.includes,
            self.excludes,
            self.include_files,
            self.exclude_files,
        ) {
            (Some(v), _, _, _) => parse_item(v).map(Filter::Includes),
            (_, Some(v), _, _) => parse_item(v).map(Filter::Excludes),
            (_, _, Some(v), _) => parse_item(v).map(Filter::IncludeFiles),
            (_, _, _, Some(v)) => parse_item(v).map(Filter::ExcludeFiles),
            (None, None, None, None) => Ok(Filter::None),
        }
    }
}

fn parse_item(item: String) -> Result<Vec<String>> {
    if let Some(filename) = item.strip_prefix('@') {
        cli::read_items_from_file(filename)
    } else {
        Ok(item
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect())
    }
}

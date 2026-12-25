//! Schema post-processing: close every object schema so MCP tool inputs reject
//! unexpected properties, and a response-size guard helper.

mod budget;
mod close;
mod output;

pub(crate) use budget::enforce_response_budget;
pub(crate) use close::close_object_map;
pub(crate) use output::output_schema;

#[cfg(test)]
mod budget_tests;
#[cfg(test)]
pub(crate) mod conformance;
#[cfg(test)]
mod inventory_tests;
#[cfg(test)]
mod router_tests;
#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;

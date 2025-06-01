# Rust Patterns & Best Practices Guide

A comprehensive guide to common Rust patterns and idioms discussed related to this project.

## Table of Contents
- [Lazy Static Initialization: `once_cell`](#lazy-static-initialization-once_cell)
- [Option Handling: `unwrap` variants](#option-handling-unwrap-variants)
- [Pattern Matching: `if let Some()`](#pattern-matching-if-let-some)
- [Reference Conversion: `as_ref()`](#reference-conversion-as_ref)
- [Async/Await: Rust vs JavaScript](#asyncawait-rust-vs-javascript)
- [Error Handling: `.context()` with `anyhow`](#error-handling-context-with-anyhow)
- [File I/O: `.lines()` and Memory Management](#file-io-lines-and-memory-management)

---

## Lazy Static Initialization: `once_cell`

The `once_cell` crate provides thread-safe, lazy initialization of static values. It's essential for efficiently managing shared resources like database connection pools and configuration.

### 🏗️ **Global Static Values with Lazy Initialization**

```rust
use once_cell::sync::OnceCell;

static DB_POOL: OnceCell<Pool<Postgres>> = OnceCell::new();
static STREETS_TABLE_NAME: OnceCell<String> = OnceCell::new();
static ADDRESSES_TABLE_NAME: OnceCell<String> = OnceCell::new();
static SCHEMA: OnceCell<String> = OnceCell::new();
```

### 🎯 **Key Benefits in Database Applications**

#### 1. **Database Connection Pool Reuse**
```rust
pub async fn get_pool() -> &'static Pool<Postgres> {
    DB_POOL.get_or_init(|| {
        let connection_string = get_connection_string();
        PgPoolOptions::new()
            .max_connections(10)
            .acquire_timeout(Duration::from_secs(10))
            .connect_lazy(&connection_string)
            .expect("Failed to create database connection pool")
    })
}
```
- ✅ Pool initialized once and reused across the entire application
- ✅ Expensive database connections are shared, not recreated
- ✅ Thread-safe: multiple threads can safely access the same pool

#### 2. **Configuration Loading**
```rust
pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| config::get_env_value("DB_OPENSTREETMAP_SCHEMA", "public"))
}
```
- ✅ Environment variables are read **once**
- ✅ Subsequent calls return the cached value instantly
- ✅ No repeated environment variable lookups

#### 3. **Thread Safety**
- `OnceCell::sync` ensures thread-safe initialization
- Multiple threads can call `get_or_init()` simultaneously without data races
- Only one thread actually performs the initialization

### 💡 **How It Works**

```rust
pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| config::get_env_value("DB_OPENSTREETMAP_SCHEMA", "public"))
}
```

- **First call**: Executes the closure, reads environment variable, stores result
- **Subsequent calls**: Returns the cached value immediately
- **Thread-safe**: If multiple threads call simultaneously, only one initializes

### 🚀 **Performance Benefits**

1. **Lazy Initialization**: Values are only computed when first needed
2. **Caching**: Environment variables are read once, not on every database operation  
3. **Memory Efficiency**: Static lifetime means no heap allocations for these values
4. **Connection Pooling**: Database pool is shared across the entire application

### 🆚 **Alternative Approaches Comparison**

#### ❌ **Without `once_cell` (Bad):**
```rust
// Creates new pool every time - EXPENSIVE!
pub fn get_pool() -> Pool<Postgres> {
    PgPoolOptions::new()
        .connect_lazy(&get_connection_string())
        .expect("Failed to create pool")
}

// Reads env var every time - SLOW!
pub fn get_schema() -> String {
    std::env::var("DB_OPENSTREETMAP_SCHEMA").unwrap_or("public".to_string())
}
```

#### ✅ **With `once_cell` (Good):**
```rust
// Pool created once, reused forever
pub async fn get_pool() -> &'static Pool<Postgres> {
    DB_POOL.get_or_init(|| /* create pool once */)
}

// Env var read once, cached forever
pub fn get_schema() -> &'static str {
    SCHEMA.get_or_init(|| /* read env once */)
}
```

### 🏢 **Real-World Benefits for Address Integration**

In address normalization systems:
- **Multiple data sources** (DGEQ, OSM, Quebec Odonyms, etc.) all need database access
- **High-volume processing** benefits from connection pooling
- **Configuration consistency** ensures all modules use the same table/schema names
- **Thread safety** allows parallel processing of different municipalities

### Quick Reference

| Feature | Benefit | Use Case |
|---------|---------|----------|
| `OnceCell<T>` | Thread-safe lazy static | Global resources |
| `.get_or_init()` | Initialize only once | Database pools, config |
| `&'static` | Zero allocation after init | Long-lived references |
| Thread-safe | No data races | Multi-threaded apps |

---

## Option Handling: `unwrap` variants

### 🚨 `unwrap()` - Dangerous but Simple

```rust
let some_value = Some(42);
let none_value: Option<i32> = None;

let x = some_value.unwrap();  // ✅ Returns 42
let y = none_value.unwrap();  // 💥 PANIC! Program crashes
```

**Use when**: You're 100% certain it contains a value (usually bad practice in production!)

### 🛡️ `unwrap_or(default)` - Safe with Default

```rust
let some_value = Some(42);
let none_value: Option<i32> = None;

let x = some_value.unwrap_or(0);   // ✅ Returns 42
let y = none_value.unwrap_or(0);   // ✅ Returns 0 (default)
```

**Use when**: You have a simple, cheap default value

### ⚡ `unwrap_or_else(closure)` - Safe with Computed Default

```rust
let some_value = Some(42);
let none_value: Option<i32> = None;

let x = some_value.unwrap_or_else(|| expensive_computation());  // ✅ Returns 42, closure NOT called
let y = none_value.unwrap_or_else(|| expensive_computation());  // ✅ Calls closure, returns result
```

**Use when**: Default value is expensive to compute or needs context

### Real-World Examples

```rust
// Configuration loading
let port = config.get("port").unwrap_or(8080);

let db_url = config.get("database_url")
    .unwrap_or_else(|| format!("postgresql://localhost/{}", app_name));

// File operations
let content = fs::read_to_string("config.txt")
    .unwrap_or_else(|_| generate_default_config());
```

### Quick Reference

| Method | Safety | When Default Computed | Use Case |
|---------|--------|----------------------|----------|
| `unwrap()` | ❌ Panics | N/A | Never in production |
| `unwrap_or(val)` | ✅ Safe | Always | Cheap defaults |
| `unwrap_or_else(fn)` | ✅ Safe | Only when needed | Expensive defaults |

---

## Pattern Matching: `if let Some()`

### When to Use `if let Some()` vs `.is_some()`

#### ✅ Use `if let Some(value)` when extracting and using the value:

```rust
let pool: Option<&Pool<Postgres>> = get_pool();

if let Some(pool) = pool {
    // pool is now the unwrapped value, ready to use
    insert_batch(&records, pool).await?;
}
```

#### ✅ Use `.is_some()` / `.is_none()` when just checking:

```rust
let transaction: Option<Transaction> = None;

if transaction.is_none() {
    // Just checking if empty, assigning new value
    transaction = Some(pool.begin().await?);
}
```

### Comparison with Alternatives

#### Preferred (Clean & Safe):
```rust
if let Some(pool) = pool {
    insert_batch(&records, pool).await?;
}
```

#### Alternative (Works but not idiomatic):
```rust
if pool.is_some() {
    let pool = pool.unwrap();
    insert_batch(&records, pool).await?;
}
```

### Rule of Thumb
- **Extracting** → `if let Some(x)`
- **Checking** → `.is_some()` / `.is_none()`

---

## Reference Conversion: `as_ref()`

The `as_ref()` method converts `&Option<T>` to `Option<&T>`, which is crucial for working with borrowed data without taking ownership.

### 🤔 **The Problem: Ownership vs Borrowing**

```rust
let osm_id: Option<OsmId> = OsmId::from_string("node/12345");

// ❌ This moves the value out of osm_id!
if let Some(id) = osm_id {
    println!("ID: {}", id.to_string());
    // osm_id is now unusable! 😱
}

// 💥 Error: value borrowed here after move
// println!("Original: {:?}", osm_id);
```

### ✅ **The Solution: `as_ref()` for Borrowing**

```rust
let osm_id: Option<OsmId> = OsmId::from_string("node/12345");

// ✅ This borrows the value, doesn't move it
if let Some(id) = osm_id.as_ref() {
    println!("ID: {}", id.to_string());
    // osm_id is still usable! 🎉
}

// ✅ Works fine - osm_id wasn't moved
println!("Original: {:?}", osm_id);
```

### 🔄 **Type Transformation**

```rust
// Before as_ref():  &Option<T>
// After as_ref():   Option<&T>

let option_value: Option<String> = Some("hello".to_string());
let option_ref: &Option<String> = &option_value;

// Convert &Option<String> → Option<&String>
let borrowed_option: Option<&String> = option_ref.as_ref();
```

### 🎯 **Real-World Use Cases**

#### **1. Multiple Uses After Pattern Matching**
```rust
let osm_id = OsmId::from_string("node/12345");

// Use it multiple times without moving
if let Some(id) = osm_id.as_ref() {
    println!("Type: {}", id.element_type);
    println!("Abbreviated: {}", id.to_string_abbreviated());
}

// Still available for other operations
if let Some(id) = osm_id.as_ref() {
    let full_string = id.to_string();
    save_to_database(&full_string);
}
```

#### **2. Method Chaining with Borrowing**
```rust
let result = osm_id
    .as_ref()                    // Option<OsmId> → Option<&OsmId>
    .map(|id| id.to_string())    // Call method on borrowed value
    .unwrap_or("unknown".to_string());
```

#### **3. Working with References in Closures**
```rust
let osm_ids: Vec<Option<OsmId>> = get_osm_ids();

// Process without taking ownership
let valid_ids: Vec<String> = osm_ids
    .iter()                           // Iterator over &Option<OsmId>
    .filter_map(|opt| opt.as_ref())   // &Option<OsmId> → Option<&OsmId>
    .map(|id| id.to_string())         // Call methods on &OsmId
    .collect();

// osm_ids is still usable!
println!("Original count: {}", osm_ids.len());
```

### 🆚 **Comparison: With vs Without `as_ref()`**

#### ❌ **Without `as_ref()` (Takes Ownership):**
```rust
let osm_id = Some(OsmId::new(OsmElementType::Node, 12345));

if let Some(id) = osm_id {        // Moves value out
    println!("{}", id.to_string());
}
// osm_id is now None! Value was moved.
```

#### ✅ **With `as_ref()` (Borrows):**
```rust
let osm_id = Some(OsmId::new(OsmElementType::Node, 12345));

if let Some(id) = osm_id.as_ref() {  // Borrows value
    println!("{}", id.to_string());
}
// osm_id still contains the original value!
```

### 🔧 **Common Patterns from Your Codebase**

#### **Testing Pattern:**
```rust
let osm_id = OsmId::from_string("node/12345");
assert!(osm_id.is_some());

// Use as_ref() to avoid moving for assertions
let osm_id = osm_id.as_ref().unwrap();
assert_eq!(osm_id.to_string(), "node/12345");
assert_eq!(osm_id.to_string_abbreviated(), "n12345");
```

#### **Database Record Processing:**
```rust
fn process_geometry(geog: &Option<Geometry<f64>>) -> Option<String> {
    geog.as_ref()                                    // &Option<T> → Option<&T>
        .and_then(|g| Some(format!("Geometry: {:?}", g)))  // Work with &Geometry
}
```

### 🧠 **Mental Model**

Think of `as_ref()` as "I want to peek inside the Option without taking the value out":

- `&Option<T>` = "Box that might contain a T, but I can't open it"
- `Option<&T>` = "Permission slip that might let me borrow a T"

### Quick Reference

| From | To | Use Case |
|------|----|----|
| `&Option<T>` | `Option<&T>` | Pattern match without moving |
| `Option<T>` | `Option<&T>` | Multiple uses of same value |
| Ownership | Borrowing | Preserve original for later use |

---

## Async/Await: Rust vs JavaScript

### 🔥 Execution Model (Biggest Difference!)

#### JavaScript - **Eager Execution**:
```javascript
const promise = fetch('/api/data'); // ⚡ Starts executing IMMEDIATELY
console.log('Request already started!');
const result = await promise; // Just waits for completion
```

#### Rust - **Lazy Execution**:
```rust
let future = fetch_data(); // 💤 Does NOTHING yet
println!("Nothing happened yet!");
let result = future.await; // ⚡ NOW it actually executes
```

### What Happens Without `.await`

#### With `.await` (Correct):
```rust
let inserted = insert_addresses_batch(
    transaction,
    &batch,
    schema,
    table_name,
)
.await?;  // Actually executes and waits for result

println!("Inserted {} records", inserted);
```

#### Without `.await` (Wrong):
```rust
let inserted = insert_addresses_batch(
    transaction,
    &batch,
    schema,
    table_name,
);  // Returns a Future, doesn't execute!

// The database insert NEVER HAPPENED! 😱
```

### Key Differences Summary

| Feature | JavaScript Promise | Rust Future |
|---------|-------------------|-------------|
| **Execution** | Eager (starts immediately) | Lazy (only when awaited) |
| **Cancellation** | ❌ Can't cancel | ✅ Easy to cancel |
| **Memory** | Heap allocated | Often stack/zero-cost |
| **Runtime** | Built-in event loop | Choose your runtime |
| **Errors** | try/catch | Result<T, E> |
| **Performance** | Runtime overhead | Compile-time optimized |

---

## Error Handling: `.context()` with `anyhow`

The `.context()` method adds descriptive error messages to make debugging much easier.

### Basic Usage

```rust
use anyhow::{Context, Result};

let header_line = lines.next().context("File is empty")??;
```

### How it Works

```rust
lines.next()                    // Returns: Option<Result<String, io::Error>>
    .context("File is empty")   // Converts None to Error with message
    ??                          // First ? handles Option, second ? handles Result
```

### Without Context (Bad):
```rust
let header_line = lines.next()??; 
// Error: "No such file or directory" (cryptic!)
```

### With Context (Good):
```rust
let header_line = lines.next().context("File is empty")??;
// Error: "File is empty" 
//   Caused by: No such file or directory (clear!)
```

### Real-World Example

```rust
for (i, line_result) in lines.enumerate() {
    let line = line_result.context(format!("Error reading line {}", i + 2))?;
    let record = parse_address_line(&line)
        .context(format!("Error parsing line {}: {}", i + 2, line))?;
}
```

**Note**: `i + 2` accounts for:
- `i` = 0-based index in data lines
- `+1` = convert to 1-based numbering  
- `+1` = account for header line consumed earlier

This gives you the **true line number in the original file**!

---

## File I/O: `.lines()` and Memory Management

### Memory-Efficient Reading

```rust
use std::io::{BufRead, BufReader};

let file = File::open("large_file.csv")?;
let reader = BufReader::new(file);
let mut lines = reader.lines(); // ✅ Lazy iterator, no memory allocation for file content
```

### How `.lines()` Works:

1. **Buffered Reading**: Uses internal buffer (typically 8KB) for efficient chunks
2. **Lazy Iteration**: Only reads next line when you call `.next()` 
3. **Memory Usage**: Only holds ~1 line + buffer in memory at any time

### Large File Handling:

#### ✅ Memory-Efficient (Good):
```rust
let mut lines = reader.lines(); // Just creates iterator
for line in lines {
    // Only ONE line is in memory at this point
    process_line(line?);
}
```

#### ❌ Memory-Inefficient (Bad):
```rust
let all_lines: Vec<String> = reader.lines().collect(); // Loads everything into RAM
```

### File Size Capabilities:
- ✅ **File size**: Can handle gigabyte+ files without memory issues
- ⚠️ **Line length**: Could fail if individual lines are extremely long (hundreds of MB per line)
- ✅ **Performance**: Efficient due to buffered I/O

### Example: CSV Processing with Error Context

```rust
use std::fs::File;
use std::io::{BufRead, BufReader};
use anyhow::{Context, Result};

fn process_csv(filename: &str) -> Result<()> {
    let file = File::open(filename)
        .context(format!("Failed to open file: {}", filename))?;
    
    let reader = BufReader::new(file);
    let mut lines = reader.lines();
    
    // Read header
    let header_line = lines.next().context("File is empty")??;
    println!("Header: {}", header_line);
    
    // Process data lines
    for (i, line_result) in lines.enumerate() {
        let line = line_result
            .context(format!("Error reading line {}", i + 2))?;
        
        let record = parse_csv_line(&line)
            .context(format!("Error parsing line {}: {}", i + 2, line))?;
        
        process_record(record)?;
    }
    
    Ok(())
}
```

---

## Best Practices Summary

1. **Error Handling**: Always use `.context()` for better debugging
2. **Option Handling**: Use `if let Some()` for extraction, `.is_none()` for checking
3. **Async**: Remember Rust futures are lazy - nothing happens without `.await`
4. **File I/O**: Use `.lines()` for memory-efficient processing of large files
5. **Defaults**: Prefer `unwrap_or_else()` over `unwrap_or()` for expensive computations

---

*This guide covers the essential Rust patterns for safe, efficient, and maintainable code. Happy coding! 🦀*

*This guide has been generated by Anthropic Claude 4 Sonnet*
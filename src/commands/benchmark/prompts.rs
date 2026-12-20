pub(super) const PROMPTS_SHORT: &[&str] = &[
    "Explain the difference between symmetric and asymmetric encryption. Cover how each works, when to use each, and give one real-world example of each. Use clear language suitable for a developer who understands networking but not cryptography. Keep your response to 3-4 paragraphs.",
    "Write a Python function called \"merge_sorted_lists\" that takes two sorted lists of integers and returns a single sorted list without using built-in sort. Include type hints, a one-line docstring, and handle edge cases (empty lists, duplicates). Then write 3 test cases that cover normal, edge, and empty input scenarios.",
    "Compare three database indexing strategies: B-tree indexes, hash indexes, and bitmap indexes. For each one, explain the data structure, what queries it optimizes, its limitations, and when you would choose it over the others. Format your answer as three sections with a brief conclusion about how to choose between them.",
];

pub(super) const PROMPTS_LONG: &[&str] = &[
    "You are a senior backend engineer reviewing a system design proposal. The proposal is for a rate-limiting service that must handle 50,000 requests per second across 12 API gateway nodes. The current design uses a centralized Redis instance with the token bucket algorithm. Each request does a Lua script call to Redis to check and decrement tokens. The team is concerned about: (1) Redis becoming a single point of failure, (2) latency overhead of the Redis round-trip on every request, and (3) handling burst traffic that exceeds 2x normal load. Write a detailed review covering: what works in the current design, what will break at scale, and your recommended alternative architecture. Include specific technology choices and explain the tradeoffs of each recommendation. Address all three concerns explicitly.",
    "A junior developer on your team submitted the following code review question: \"I'm building a REST API that needs to handle file uploads up to 100MB. Users upload documents that get processed asynchronously. Right now I'm accepting the upload in a single POST request, saving to disk, then putting a job on a queue. But large uploads are timing out and I'm worried about memory.\" Write a thorough response covering: (1) why the current approach fails for large files, (2) how to implement chunked/multipart uploads correctly, (3) how to handle resume after network failure, (4) a recommended architecture for the async processing pipeline, and (5) error handling and user feedback patterns. Include code pseudocode where helpful.",
    "Explain the CAP theorem and its practical implications for distributed database design. Start with the theoretical foundation, then walk through three real systems (one CP, one AP, one that attempts tunable consistency) and explain how each makes its tradeoff. For each system, describe a scenario where its tradeoff causes a real user-visible problem and how engineering teams typically mitigate it. Conclude with guidance on how to choose between CP and AP for a new project, considering factors like data sensitivity, user expectations, and operational complexity.",
];

pub(super) fn select_prompts(max_tokens: u32) -> &'static [&'static str] {
    if max_tokens <= 600 {
        PROMPTS_SHORT
    } else {
        PROMPTS_LONG
    }
}

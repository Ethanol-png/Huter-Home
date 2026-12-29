package huter.core

/** The same four answers as on the PC. [UNKNOWN] is never shown as good. */
enum class Status { GOOD, ATTENTION, URGENT, UNKNOWN }

/** Where the person goes to change something. Hüter opens the page and changes nothing. */
enum class Page { SECURITY, UPDATE, DEVELOPER, ACCESSIBILITY, PRIVATE_DNS, WIFI }

data class Finding(
    val id: String,
    val status: Status,
    val title: String,
    val means: String,
    val page: Page? = null,
)

data class Overview(val score: Int?, val verdict: String, val findings: List<Finding>)

private const val URGENT_CAP = 49
private const val ATTENTION_COST = 15
private const val URGENT_COST = 40

/**
 * Unknown findings don't move the score. One urgent finding caps it, and
 * "protected" needs an answer to every check.
 */
fun overview(findings: List<Finding>): Overview {
    val known = findings.filter { it.status != Status.UNKNOWN }
    val urgent = findings.count { it.status == Status.URGENT }
    val attention = findings.count { it.status == Status.ATTENTION }
    val score = if (known.isEmpty()) {
        null
    } else {
        val points = (100 - urgent * URGENT_COST - attention * ATTENTION_COST).coerceAtLeast(0)
        if (urgent > 0) points.coerceAtMost(URGENT_CAP) else points
    }
    val verdict = when {
        urgent > 0 -> "Needs you"
        score == null -> "Not checked"
        attention > 0 -> "Some things to look at"
        known.size < findings.size -> "Good as far as Hüter could check"
        else -> "Your phone is in good shape"
    }
    val order = listOf(Status.URGENT, Status.ATTENTION, Status.UNKNOWN, Status.GOOD)
    return Overview(score, verdict, findings.sortedBy { order.indexOf(it.status) })
}

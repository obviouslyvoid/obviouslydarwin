// SPDX-License-Identifier: MIT
// Execute the actual 0135 helpers against a small pmap and CPU refill.
#include <assert.h>
#include <stdbool.h>
#include <stdint.h>
#include <stddef.h>
#define ARM_PGBYTES 16384ULL
#define CHUNK (1ULL << 22)
#define P ARM_PGBYTES
#define os_atomic_add(ptr, n, order) (*(ptr) += (n))
#define os_atomic_inc(ptr, order) (++*(ptr))
struct page { unsigned number; struct page *next; };
typedef struct page *vm_page_t;
typedef struct { vm_page_t vmpl_head; unsigned vmpl_count; } vm_page_list_t;
#define VM_PAGE_NULL NULL
#define NEXT_PAGE(m) ((m)->next)
#define NEXT_PAGE_PTR(m) (&(m)->next)
#define VM_PAGE_GET_PHYS_PAGE(m) ((m)->number)
typedef struct { uint32_t prot; uint64_t pa; } pt_entry_t;
typedef struct test_pmap { pt_entry_t pages[8]; } *pmap_t;
static struct { uint64_t ram_phys, user_va_limit; } hosted_info = { P, 8 * P };
static bool hosted_pa_in_window(uint64_t pa) { return pa >= hosted_info.ram_phys && pa < 2 * CHUNK; }
static pt_entry_t hosted_walk(pmap_t p, uint64_t va) { assert(va < 8 * P); return p->pages[va/P]; }
#define hosted_pte_prot(pte, user) ((pte).prot)
#define pte_to_pa(pte) ((pte).pa)
static unsigned marked, checked, calls;
static bool reject;
static uint64_t start, length;
#define hosted_nested_mark(pmap, at) (marked |= 1u << ((at)/P))
#define hosted_check_filled(pmap, at, pa, prot) (checked |= 1u << ((at)/P))
#define HPC(op, task, va, len, prot, pa) submit(pmap, va, len, prot, pa)
static int submit(pmap_t p, uint64_t va, uint64_t len, uint32_t prot, uint64_t pa)
{
    calls++;
    start = va;
    length = len;
    assert(pa / CHUNK == (pa + len - 1) / CHUNK);
    for (uint64_t i = 0; i < len; i += P) {
        pt_entry_t entry = hosted_walk(p, va + i);
        assert(entry.pa == pa + i && entry.prot == prot && (marked & (1u << ((va+i)/P))));
    }
    return reject;
}
#include "runs.h"

static void check_run(pmap_t p, unsigned first, unsigned end)
{
    marked = checked = calls = 0;
    assert(hosted_map_run_locked(p, 3*P, p->pages[3].pa, 5) == !reject);
    assert(calls == 1 && start == first * P && length == (end - first) * P);
    assert(marked == (1u << end) - (1u << first));
    assert(checked == (reject ? 0 : marked));
}

int main(void)
{
    struct page pages[8] = {{7,NULL},{6,NULL},{5,NULL},{9,NULL},{10,NULL},{3,NULL},{2,NULL},{1,NULL}};
    for (unsigned i = 0; i < 7; ++i) pages[i].next = &pages[i+1];
    vm_page_list_t list = { pages, 8 };
    hosted_order_refill(&list);
    unsigned expected[] = {5,6,7,9,10,1,2,3};
    vm_page_t cur = list.vmpl_head;
    for (unsigned i = 0; i < 8; ++i, cur = cur->next) assert(cur && cur->number == expected[i]);
    assert(!cur && list.vmpl_count == 8 && hosted_refill_flipped == 4 && hosted_refill_pages == 8);

    struct test_pmap storage;
    pmap_t p = &storage;
    for (unsigned i = 0; i < 8; ++i) p->pages[i] = (pt_entry_t){5, (10+i)*P};
    check_run(p,0,8);
    assert(hosted_run_calls == 1 && hosted_run_extra == 7);
    p->pages[1].prot = 0;
    p->pages[5].prot = 1;
    check_run(p,2,5);
    p->pages[2].pa += 20*P;
    p->pages[4].pa += 20*P;
    check_run(p,3,4);
    for (unsigned i = 0; i < 8; ++i) p->pages[i] = (pt_entry_t){5, CHUNK-4*P+i*P};
    check_run(p,0,4);
    for (unsigned i = 0; i < 8; ++i) p->pages[i].pa += 2*P;
    hosted_info.user_va_limit = 6*P;
    check_run(p,2,6);
    reject = true;
    check_run(p,2,6);
    assert(hosted_run_calls == 4 && hosted_run_extra == 15);
    return 0;
}

; A pointer walked through a loop: `phi ptr [%start, %entry], [%p.next, %loop]`,
; the shape RenderBox's path_distance (iOS 27, SpringBoard) was refused for with
; "a phi of pointers whose operand comes in over a loop edge".
;
; Hand-written, not Apple's. Threads 0, 1 and 2 each write four words from word
; tid * 4 on, through a pointer the loop steps by one i32: tid * 10 + 1 .. + 4.
; The 48-byte buffer comes back as 1 2 3 4 11 12 13 14 21 22 23 24 (host-test.sh
; checks the first six). The phi has no register for the resource, only for the
; byte offset (resolve_pointer_phi), and the back edge's %14 is checked to name
; the same buffer once it is translated.

target datalayout = "e-p:64:64:64-i1:8:8-i8:8:8-i16:16:16-i32:32:32-i64:64:64-f32:32:32-f64:64:64-v16:16:16-v24:32:32-v32:32:32-v48:64:64-v64:64:64-v96:128:128-v128:128:128-v192:256:256-v256:256:256-v512:512:512-v1024:1024:1024-n8:16:32"
target triple = "air64-apple-ios16.5.0"

define void @ptrloop(ptr addrspace(1) %0, i32 %1) local_unnamed_addr {
  %3 = icmp ult i32 %1, 3
  br i1 %3, label %4, label %16

4:
  %5 = shl i32 %1, 2
  %6 = zext i32 %5 to i64
  %7 = getelementptr inbounds i32, ptr addrspace(1) %0, i64 %6
  %8 = mul i32 %1, 10
  br label %9

9:
  %10 = phi ptr addrspace(1) [ %7, %4 ], [ %14, %9 ]
  %11 = phi i32 [ 1, %4 ], [ %13, %9 ]
  %12 = add i32 %8, %11
  store i32 %12, ptr addrspace(1) %10, align 4
  %13 = add i32 %11, 1
  %14 = getelementptr inbounds i32, ptr addrspace(1) %10, i64 1
  %15 = icmp ult i32 %13, 5
  br i1 %15, label %9, label %16

16:
  ret void
}

!air.kernel = !{!14}
!air.version = !{!9}
!air.language_version = !{!10}

!9 = !{i32 2, i32 5, i32 0}
!10 = !{!"Metal", i32 3, i32 0, i32 0}
!14 = !{ptr @ptrloop, !15, !16}
!15 = !{}
!16 = !{!17, !18}
!17 = !{i32 0, !"air.buffer", !"air.location_index", i32 0, i32 1, !"air.read_write", !"air.address_space", i32 1, !"air.arg_type_size", i32 4, !"air.arg_type_align_size", i32 4, !"air.arg_type_name", !"uint", !"air.arg_name", !"out"}
!18 = !{i32 1, !"air.thread_index_in_threadgroup", !"air.arg_type_name", !"uint", !"air.arg_name", !"tid"}

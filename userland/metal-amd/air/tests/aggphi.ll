; The shapes RenderBox's `uber` shader (iOS 27, SpringBoard's CoreAnimation)
; was refused for, one after another, in a kernel that can be dispatched:
;   - a phi of a struct (`uber_fragment`'s `{ <4 x half>, i8 }` sample results)
;   - insertvalue into a member of a poison nested array (`uber_vertex`)
;   - a struct and an array passed BY VALUE to a function of the module
;     (Gradient::color's ShaderState and colours)
;   - fmax3 / fmin3
;   - a select between two places in ONE buffer (the gradient stops' search)
;
; Hand-written, not Apple's. Thread t writes, through
;   select(t < 6, &out[t], &out[11]),
; sum({7, 8} or {9, 10}, [[t], [100]]) clamped by fmax3/fmin3 to itself:
; 115 116 121 122 123 124 for threads 0..5 (host-test.sh checks those six).

target datalayout = "e-p:64:64:64-i1:8:8-i8:8:8-i16:16:16-i32:32:32-i64:64:64-f32:32:32-f64:64:64-v16:16:16-v24:32:32-v32:32:32-v48:64:64-v64:64:64-v96:128:128-v128:128:128-v192:256:256-v256:256:256-v512:512:512-v1024:1024:1024-n8:16:32"
target triple = "air64-apple-ios16.5.0"

define internal fastcc i32 @sum({ i32, i32 } %0, [2 x [1 x i32]] %1) unnamed_addr {
  %3 = extractvalue { i32, i32 } %0, 0
  %4 = extractvalue { i32, i32 } %0, 1
  %5 = extractvalue [2 x [1 x i32]] %1, 0, 0
  %6 = extractvalue [2 x [1 x i32]] %1, 1, 0
  %7 = add i32 %3, %4
  %8 = add i32 %5, %6
  %9 = add i32 %7, %8
  ret i32 %9
}

declare float @air.fmax3.f32(float, float, float) local_unnamed_addr
declare float @air.fmin3.f32(float, float, float) local_unnamed_addr

define void @aggphi(ptr addrspace(1) %0, i32 %1) local_unnamed_addr {
  %3 = icmp ult i32 %1, 2
  br i1 %3, label %4, label %7

4:
  %5 = insertvalue { i32, i32 } poison, i32 7, 0
  %6 = insertvalue { i32, i32 } %5, i32 8, 1
  br label %10

7:
  %8 = insertvalue { i32, i32 } poison, i32 9, 0
  %9 = insertvalue { i32, i32 } %8, i32 10, 1
  br label %10

10:
  %11 = phi { i32, i32 } [ %6, %4 ], [ %9, %7 ]
  %12 = insertvalue [2 x [1 x i32]] poison, i32 %1, 0, 0
  %13 = insertvalue [2 x [1 x i32]] %12, i32 100, 1, 0
  %14 = tail call fastcc i32 @sum({ i32, i32 } %11, [2 x [1 x i32]] %13)
  %15 = uitofp i32 %14 to float
  %16 = tail call float @air.fmax3.f32(float %15, float 0.0, float 1.0)
  %17 = tail call float @air.fmin3.f32(float %16, float 1000.0, float 2000.0)
  %18 = fptoui float %17 to i32
  %19 = icmp ult i32 %1, 6
  %20 = zext i32 %1 to i64
  %21 = getelementptr inbounds i32, ptr addrspace(1) %0, i64 %20
  %22 = getelementptr inbounds i32, ptr addrspace(1) %0, i64 11
  %23 = select i1 %19, ptr addrspace(1) %21, ptr addrspace(1) %22
  store i32 %18, ptr addrspace(1) %23, align 4
  ret void
}

!air.kernel = !{!14}
!air.version = !{!9}
!air.language_version = !{!10}

!9 = !{i32 2, i32 5, i32 0}
!10 = !{!"Metal", i32 3, i32 0, i32 0}
!14 = !{ptr @aggphi, !15, !16}
!15 = !{}
!16 = !{!17, !18}
!17 = !{i32 0, !"air.buffer", !"air.location_index", i32 0, i32 1, !"air.read_write", !"air.address_space", i32 1, !"air.arg_type_size", i32 4, !"air.arg_type_align_size", i32 4, !"air.arg_type_name", !"uint", !"air.arg_name", !"out"}
!18 = !{i32 1, !"air.thread_index_in_threadgroup", !"air.arg_type_name", !"uint", !"air.arg_name", !"tid"}

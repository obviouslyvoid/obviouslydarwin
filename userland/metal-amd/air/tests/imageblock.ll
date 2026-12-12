; A compute kernel with an explicit-layout imageblock, the shape of CoreAnimation's blur
; kernels (iOS 27 24B156 QuartzCore: blur_copy_compute, compute_simd_blur_N):
;
;     struct D { uint v; };
;     kernel void iblock(imageblock<D, imageblock_layout_explicit> block,
;                        device uint *out [[buffer(0)]],
;                        ushort2 tid [[thread_position_in_threadgroup]],
;                        uint index [[thread_index_in_threadgroup]])
;     {
;         block.data(tid)->v = index * 7;
;         threadgroup_barrier(mem_flags::mem_threadgroup_imageblock);
;         out[index] = block.data(ushort2(3, 3) - tid)->v;
;     }
;
; Over one 4x4 threadgroup, thread t reads the pixel mirrored through the centre, which
; thread 15 - t wrote: out = 105 98 91 84 77 70 ... Hand-written; nothing here comes out of
; Apple's libraries.

source_filename = "iblock"
target datalayout = "e-p:64:64:64-i1:8:8-i8:8:8-i16:16:16-i32:32:32-i64:64:64-f32:32:32-f64:64:64-v16:16:16-v24:32:32-v32:32:32-v48:64:64-v64:64:64-v96:128:128-v128:128:128-v192:256:256-v256:256:256-v512:512:512-v1024:1024:1024-n8:16:32"
target triple = "air64_v27-apple-ios27.0.0"

%"struct.metal::_imageblock_base" = type { ptr addrspace(4) }

declare ptr addrspace(4) @air.imageblock_data(<2 x i16>, i32, i16) local_unnamed_addr
declare void @air.wg.barrier(i32, i32, i32) local_unnamed_addr

define void @iblock(%"struct.metal::_imageblock_base" %0, ptr addrspace(1) %1, <2 x i16> %2, i32 %3) local_unnamed_addr {
  %5 = tail call ptr addrspace(4) @air.imageblock_data(<2 x i16> %2, i32 0, i16 0)
  %6 = mul i32 %3, 7
  store i32 %6, ptr addrspace(4) %5, align 4
  tail call void @air.wg.barrier(i32 8, i32 5, i32 1)
  %7 = sub <2 x i16> <i16 3, i16 3>, %2
  %8 = tail call ptr addrspace(4) @air.imageblock_data(<2 x i16> %7, i32 0, i16 0)
  %9 = load i32, ptr addrspace(4) %8, align 4
  %10 = zext i32 %3 to i64
  %11 = getelementptr inbounds i32, ptr addrspace(1) %1, i64 %10
  store i32 %9, ptr addrspace(1) %11, align 4
  ret void
}

!air.kernel = !{!0}
!air.version = !{!7}
!air.language_version = !{!8}

!0 = !{ptr @iblock, !1, !2}
!1 = !{}
!2 = !{!3, !5, !9, !10}
!3 = !{i32 0, !"air.imageblock", !"explicit", !"air.imageblock_data_size", i32 4, !"air.struct_type_info", !4, !"air.arg_type_align_size", i32 4, !"air.arg_type_name", !"imageblock<D, layout_explicit>", !"air.arg_name", !"block"}
!4 = !{i32 0, i32 4, i32 0, !"uint", !"v"}
!5 = !{i32 1, !"air.buffer", !"air.location_index", i32 0, i32 1, !"air.read_write", !"air.address_space", i32 1, !"air.arg_type_size", i32 4, !"air.arg_type_align_size", i32 4, !"air.arg_type_name", !"uint", !"air.arg_name", !"out"}
!7 = !{i32 2, i32 7, i32 0}
!8 = !{!"Metal", i32 3, i32 2, i32 0}
!9 = !{i32 2, !"air.thread_position_in_threadgroup", !"air.arg_type_name", !"ushort2", !"air.arg_name", !"tid"}
!10 = !{i32 3, !"air.thread_index_in_threadgroup", !"air.arg_type_name", !"uint", !"air.arg_name", !"index"}

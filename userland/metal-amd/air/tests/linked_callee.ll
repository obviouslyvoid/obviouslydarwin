; The [[visible]] function linked_caller.ll calls, in a module of its own as Metal hands a
; pipeline's linked function to a driver:
;
;     [[visible]] float4 custom_fn(float4 p) { return float4(p.xy * 2, 0.25, 1); }
;
; Hand-written; nothing here comes out of Apple's libraries.

source_filename = "custom_fn"
target datalayout = "e-p:64:64:64-i1:8:8-i8:8:8-i16:16:16-i32:32:32-i64:64:64-f32:32:32-f64:64:64-v16:16:16-v24:32:32-v32:32:32-v48:64:64-v64:64:64-v96:128:128-v128:128:128-v192:256:256-v256:256:256-v512:512:512-v1024:1024:1024-n8:16:32"
target triple = "air64_v27-apple-ios27.0.0"

define <4 x float> @custom_fn(<4 x float> %0) local_unnamed_addr {
  %2 = fmul fast <4 x float> %0, <float 2.0, float 2.0, float 0.0, float 0.0>
  %3 = shufflevector <4 x float> %2, <4 x float> <float 0.0, float 0.0, float 0.25, float 1.0>, <4 x i32> <i32 0, i32 1, i32 6, i32 7>
  ret <4 x float> %3
}

!air.version = !{!0}
!air.language_version = !{!1}
!air.visible = !{!2}

!0 = !{i32 2, i32 7, i32 0}
!1 = !{!"Metal", i32 3, i32 2, i32 0}
!2 = !{ptr @custom_fn, !3, !4}
!3 = !{}
!4 = !{}

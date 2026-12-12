; A fragment using texture 2 and sampler 5. Width and read use no sampler.
target triple = "air64-apple-ios27.0.0"

declare i32 @air.get_width_texture_2d(ptr addrspace(1), i32)
declare { <4 x float>, i8 } @air.sample_texture_2d.v4f32(ptr addrspace(1), ptr addrspace(2), <2 x float>, i1, <2 x i32>, i1, float, float, i32)
declare { <4 x float>, i8 } @air.read_texture_2d.v4f32(ptr addrspace(1), <2 x i32>, i32, i32)

declare ptr addrspace(2) @air.get_read_sampler()
declare { <4 x float>, i8 } @air.read_texture_2d.i16.v4f32(ptr addrspace(1), ptr addrspace(2), <2 x i16>, <2 x i16>, i16, i32)

define <{ <4 x float> }> @texture_slots(ptr addrspace(1) %tex, ptr addrspace(2) %samp) {
  %width = call i32 @air.get_width_texture_2d(ptr addrspace(1) %tex, i32 0)
  %x = sub i32 %width, 1
  %xy = insertelement <2 x i32> zeroinitializer, i32 %x, i32 0
  %a = call { <4 x float>, i8 } @air.read_texture_2d.v4f32(ptr addrspace(1) %tex, <2 x i32> %xy, i32 0, i32 0)
  %b = call { <4 x float>, i8 } @air.sample_texture_2d.v4f32(ptr addrspace(1) %tex, ptr addrspace(2) %samp, <2 x float> zeroinitializer, i1 true, <2 x i32> zeroinitializer, i1 false, float 0.0, float 0.0, i32 0)
  %va = extractvalue { <4 x float>, i8 } %a, 0
  %vb = extractvalue { <4 x float>, i8 } %b, 0
  %token = call ptr addrspace(2) @air.get_read_sampler()
  %xy16 = trunc <2 x i32> %xy to <2 x i16>
  %c = call { <4 x float>, i8 } @air.read_texture_2d.i16.v4f32(ptr addrspace(1) %tex, ptr addrspace(2) %token, <2 x i16> %xy16, <2 x i16> zeroinitializer, i16 2, i32 0)
  %vc = extractvalue { <4 x float>, i8 } %c, 0
  %ab = fadd <4 x float> %va, %vb
  %sum = fadd <4 x float> %ab, %vc
  %out = insertvalue <{ <4 x float> }> undef, <4 x float> %sum, 0
  ret <{ <4 x float> }> %out
}

!air.version = !{!0}
!air.language_version = !{!1}
!air.fragment = !{!2}
!0 = !{i32 2, i32 3, i32 0}
!1 = !{!"Metal", i32 2, i32 3, i32 0}
!2 = !{ptr @texture_slots, !3, !5}
!3 = !{!4}
!4 = !{!"air.render_target", i32 0, i32 0, !"air.arg_type_name", !"float4", !"air.arg_name", !"out"}
!5 = !{!6, !7}
!6 = !{i32 0, !"air.texture", !"air.location_index", i32 2, i32 1, !"air.sample", !"air.arg_type_name", !"texture2d<float, sample>", !"air.arg_name", !"tex"}
!7 = !{i32 1, !"air.sampler", !"air.location_index", i32 5, i32 1, !"air.arg_type_name", !"sampler", !"air.arg_name", !"samp"}
